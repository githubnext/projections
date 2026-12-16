//! Where a saved document's custom renderer comes from: the repository's
//! definition at the document's revision, else its working tree's (see
//! [`from_repository`]), or a built bundle in a projections folder, laid out as
//! a repository's `.github/projections` is (definitions, and each renderer's
//! built `index.html` and `renderer.json`). Only a bundle's two files are ever
//! served, and only into the sandboxed renderer frame.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::fixtures::RENDERER_FILES;

/// The definition a saved document records (both sides of a comparison share it).
pub fn definition(document: &Value) -> &Value {
    if document["format"] == "projections.comparison" {
        &document["after"]["provenance"]["definition"]
    } else {
        &document["provenance"]["definition"]
    }
}

/// The custom renderer bundle the document's definition names, repository-relative; `None` for a built-in renderer.
pub fn bundle(document: &Value) -> Option<&str> {
    definition(document)["renderer"]["bundle"].as_str()
}

/// `document` as a page that leaves custom renderers out draws it, with the built-in renderer for its schema: its
/// definition (each side's, for a comparison) names no custom renderer.
pub fn with_builtin_renderer(document: &Value) -> Value {
    let mut document = document.clone();
    let sides: &[&str] = if document["format"] == "projections.comparison" {
        &["before", "after"]
    } else {
        &[]
    };
    let mut definitions: Vec<&mut Value> = Vec::new();
    if sides.is_empty() {
        definitions.extend(document.pointer_mut("/provenance/definition"));
    } else if let Some(object) = document.as_object_mut() {
        for (key, side) in object.iter_mut() {
            if sides.contains(&key.as_str()) {
                definitions.extend(side.pointer_mut("/provenance/definition"));
            }
        }
    }
    for definition in definitions {
        if definition["renderer"]["bundle"].is_string()
            && let Some(definition) = definition.as_object_mut()
        {
            definition.remove("renderer");
        }
    }
    document
}

/// The projection a saved document presents.
pub fn projection(document: &Value) -> &str {
    definition(document)["id"].as_str().unwrap_or_default()
}

/// The projections folder a saved document's run keeps beside its documents: `RUN/projections` for
/// `RUN/documents/NAME.json`, when it is a directory.
pub fn beside(document: &Path) -> Option<PathBuf> {
    let documents = std::path::absolute(document).ok()?.parent()?.to_path_buf();
    if documents.file_name()? != "documents" {
        return None;
    }
    let folder = documents.parent()?.join("projections");
    folder.is_dir().then_some(folder)
}

/// The directory in `folder` that holds the bundle a definition names (`.github/projections/ID/renderer/dist`): the
/// path itself under the folder, else the shortest of its endings that does, so a folder copied from
/// `.github/projections` finds `ID/renderer/dist`. It must hold both bundle files as regular files, and stay inside
/// the folder.
pub fn find(folder: &Path, bundle: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = Path::new(bundle)
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let root = folder.canonicalize().ok()?;
    (0..parts.len()).find_map(|start| {
        let directory = parts[start..].iter().fold(root.clone(), |path, part| path.join(part));
        let canonical = directory.canonicalize().ok()?;
        let regular = RENDERER_FILES
            .iter()
            .all(|name| std::fs::symlink_metadata(canonical.join(name)).is_ok_and(|metadata| metadata.file_type().is_file()));
        (canonical.starts_with(&root) && regular).then_some(canonical)
    })
}

/// The built bundle of the document's custom renderer: from `projections` when given, else from the projections
/// folder beside the document (see [`beside`]). `None` when the document names a built-in renderer; an error saying
/// which renderer is missing, and how to supply it, when neither folder has it.
pub fn locate(document: &Value, path: Option<&Path>, projections: Option<&Path>) -> Result<Option<PathBuf>> {
    let Some(bundle) = bundle(document) else {
        return Ok(None);
    };
    let folder = match projections {
        Some(folder) => {
            if !folder.is_dir() {
                bail!("--projections {} isn't a directory", folder.display());
            }
            Some(folder.to_path_buf())
        }
        None => path.and_then(beside),
    };
    if let Some(found) = folder.as_deref().and_then(|folder| find(folder, bundle)) {
        return Ok(Some(found));
    }
    bail!("{}", missing(document, folder.as_deref()))
}

/// Why the document's custom renderer can't be shown, and how to supply it.
pub fn missing(document: &Value, folder: Option<&Path>) -> String {
    let id = projection(document);
    let bundle = bundle(document).unwrap_or_default();
    let looked = match folder {
        Some(folder) => format!("{} doesn't hold its built bundle", folder.display()),
        None => "no projections folder was given, and none sits beside the document's documents/ folder".to_owned(),
    };
    format!(
        "The projection {id} draws with its custom renderer {bundle}, and {looked}. Pass --projections DIR (projections with open_projection): a folder laid out as .github/projections, holding that renderer's built bundle (index.html and renderer.json)"
    )
}

/// The revision whose definition serves the custom renderer `definition` names: `revision` when the repository at
/// `repo` defines it there with its bundle, else the working tree's when that does (a saved document's commit the
/// repository lacks, or one whose history never had the definition); an error saying why otherwise.
pub fn renderer_revision(repo: &Path, definition: &Value, revision: &str) -> Result<String> {
    let runner = crate::runtime::Runner::new(repo.to_path_buf(), false);
    let id = definition["id"]
        .as_str()
        .context("The document's definition has no projection ID")?;
    // Both files: a bundle missing either never loads in the renderer frame.
    let at = |revision: &str| {
        RENDERER_FILES
            .iter()
            .try_for_each(|name| runner.renderer_file(id, revision, name).map(|_| ()))
    };
    let error = match at(revision) {
        Ok(()) => return Ok(revision.to_owned()),
        Err(error) => error,
    };
    if revision != "working-tree" && at("working-tree").is_ok() {
        return Ok("working-tree".to_owned());
    }
    Err(error.context(format!(
        "The custom renderer {} isn't in this repository at {}{}",
        bundle_of(definition),
        if revision == "working-tree" {
            "the working tree".to_owned()
        } else {
            format!("{revision} or in the working tree")
        },
        "; pass --projections DIR, a folder laid out as .github/projections holding its built bundle"
    )))
}

/// The revision whose definition serves a document's custom renderer from a repository, and, when the renderer is
/// withheld (the built-in one for its schema draws instead), why.
pub struct FromRepository {
    pub revision: String,
    pub withheld: Option<String>,
}

/// How the repository at `repo` serves the custom renderer `definition` names at `revision` (see
/// [`renderer_revision`]). Without trust, a renderer the repository lacks would be withheld anyway, so it is, and says
/// why; with trust, it is an error.
pub fn from_repository(repo: &Path, trust: bool, definition: &Value, revision: &str) -> Result<FromRepository> {
    let withheld = |revision: &str, why: String| FromRepository {
        revision: revision.to_owned(),
        withheld: Some(why),
    };
    let revision = match renderer_revision(repo, definition, revision) {
        Ok(revision) => revision,
        Err(error) if !trust => return Ok(withheld(revision, format!("{error:#}"))),
        Err(error) => return Err(error),
    };
    if !trust && crate::runtime::Runner::renderer_requires_trust(definition) {
        let bundle = bundle_of(definition);
        return Ok(withheld(
            &revision,
            format!("The custom renderer {bundle} is repository code, so it needs --trust"),
        ));
    }
    Ok(FromRepository { revision, withheld: None })
}

fn bundle_of(definition: &Value) -> &str {
    definition["renderer"]["bundle"].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_without_custom_renderers_draws_with_the_built_in_one() {
        let custom = serde_json::json!({"id": "files", "renderer": {"bundle": "ui"}});
        let builtin = serde_json::json!({"id": "files"});
        let side = |definition: &Value| serde_json::json!({"provenance": {"definition": definition}});
        let comparison = serde_json::json!({"format": "projections.comparison", "before": side(&custom), "after": side(&custom)});
        let drawn = super::with_builtin_renderer(&comparison);
        assert_eq!(super::bundle(&drawn), None);
        assert_eq!(drawn["before"]["provenance"]["definition"], builtin);
        let extraction = serde_json::json!({"format": "projections.extraction", "provenance": {"definition": custom}});
        assert_eq!(super::with_builtin_renderer(&extraction)["provenance"]["definition"], builtin);
        // A built-in renderer it names stays.
        let named = serde_json::json!({"provenance": {"definition": {"id": "files", "renderer": "graph"}}});
        assert_eq!(super::with_builtin_renderer(&named), named);
    }

    use super::*;
    use serde_json::json;

    fn document(bundle: &str) -> Value {
        json!({"format": "projections.extraction", "provenance": {"definition": {"id": "flags", "renderer": {"bundle": bundle}}}})
    }

    fn built(directory: &Path) {
        std::fs::create_dir_all(directory).unwrap();
        for name in RENDERER_FILES {
            std::fs::write(directory.join(name), "x").unwrap();
        }
    }

    #[test]
    fn a_bundle_is_found_by_the_ending_of_its_repository_path() {
        let run = tempfile::tempdir().unwrap();
        let folder = run.path().join("projections");
        built(&folder.join("flags/renderer/dist"));
        std::fs::create_dir_all(run.path().join("documents")).unwrap();
        let saved = run.path().join("documents/flags.json");
        let found = locate(&document(".github/projections/flags/renderer/dist"), Some(&saved), None).unwrap();
        assert_eq!(found, Some(folder.join("flags/renderer/dist").canonicalize().unwrap()));
        assert_eq!(
            locate(&json!({"format": "projections.extraction"}), Some(&saved), None).unwrap(),
            None
        );
    }

    #[test]
    fn a_missing_or_incomplete_bundle_says_how_to_supply_it() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder.path().join("flags/renderer/dist")).unwrap();
        std::fs::write(folder.path().join("flags/renderer/dist/index.html"), "x").unwrap();
        let error = locate(&document(".github/projections/flags/renderer/dist"), None, Some(folder.path()))
            .unwrap_err()
            .to_string();
        assert!(error.contains("flags draws with its custom renderer"), "{error}");
        assert!(error.contains("--projections DIR"), "{error}");
        let error = locate(&document("a/dist"), Some(Path::new("/nowhere/x.json")), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("none sits beside"), "{error}");
    }

    #[test]
    fn a_bundle_never_resolves_outside_its_folder() {
        let outside = tempfile::tempdir().unwrap();
        built(&outside.path().join("dist"));
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(find(folder.path(), "../dist"), None);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.path().join("dist"), folder.path().join("dist")).unwrap();
            assert_eq!(find(folder.path(), "dist"), None);
        }
    }
}
