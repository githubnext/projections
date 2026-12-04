//! Where a saved document's custom renderer comes from when no repository
//! revision defines it: a built bundle in a projections folder, laid out as a
//! repository's `.github/projections` is (definitions, and each renderer's
//! built `index.html` and `renderer.json`). Only the bundle's two files are
//! ever served, and only into the sandboxed renderer frame.

use std::path::{Component, Path, PathBuf};

use anyhow::{Result, bail};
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
        let regular = RENDERER_FILES.iter().all(|name| {
            std::fs::symlink_metadata(canonical.join(name)).is_ok_and(|metadata| metadata.file_type().is_file())
        });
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

#[cfg(test)]
mod tests {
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
        assert_eq!(locate(&json!({"format": "projections.extraction"}), Some(&saved), None).unwrap(), None);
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
