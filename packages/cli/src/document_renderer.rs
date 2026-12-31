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

/// The custom renderer the document's definition names (its package or bundle), as written; `None` for a built-in
/// renderer.
pub fn bundle(document: &Value) -> Option<&str> {
    Some(crate::renderer_source::named(definition(document))).filter(|named| !named.is_empty())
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
    let root = folder.canonicalize().ok()?;
    endings(&root, bundle)?
        .into_iter()
        .find_map(|directory| bundle_in(&root, &directory))
}

/// The output of the renderer package a definition names (`{source}`) in `folder`, found as [`find`] finds a bundle:
/// the package's own `renderer.json` says where its output is, a directory holding both bundle files, or one HTML
/// document, laid out with the package's manifest as a bundle in the per-user cache.
pub fn find_package(folder: &Path, package: &str) -> Option<PathBuf> {
    let root = folder.canonicalize().ok()?;
    endings(&root, package)?.into_iter().find_map(|directory| {
        let bytes = std::fs::read(directory.join(crate::renderer_source::SOURCE_FILE)).ok()?;
        let source = crate::renderer_source::parse_bytes(&bytes).ok()?;
        match &source.output {
            crate::renderer_source::Output::Directory(output) => bundle_in(&root, &directory.join(output)),
            crate::renderer_source::Output::Document(file) => {
                // One HTML document: laid out as a bundle with the package's manifest, as the repository serves it.
                let canonical = directory.join(file).canonicalize().ok()?;
                let regular = std::fs::symlink_metadata(&canonical).is_ok_and(|metadata| metadata.is_file());
                let html = (canonical.starts_with(&root) && regular).then(|| std::fs::read(&canonical).ok())??;
                crate::renderer_source::document_bundle(&html, &source.manifest_bytes()).ok()
            }
        }
    })
}

/// `path` under `root`, then each shorter ending of it, nearest first; `None` for a path that isn't plain parts.
fn endings(root: &Path, path: &str) -> Option<Vec<PathBuf>> {
    let parts: Vec<&str> = Path::new(path)
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    Some(
        (0..parts.len())
            .map(|start| parts[start..].iter().fold(root.to_path_buf(), |path, part| path.join(part)))
            .collect(),
    )
}

/// `directory`, canonical, when it stays inside `root` and holds both bundle files as regular files.
fn bundle_in(root: &Path, directory: &Path) -> Option<PathBuf> {
    let canonical = directory.canonicalize().ok()?;
    let regular = RENDERER_FILES
        .iter()
        .all(|name| std::fs::symlink_metadata(canonical.join(name)).is_ok_and(|metadata| metadata.file_type().is_file()));
    (canonical.starts_with(root) && regular).then_some(canonical)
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
    let package = definition(document)["renderer"]["source"].is_string();
    let found = folder.as_deref().and_then(|folder| {
        if package {
            find_package(folder, bundle)
        } else {
            find(folder, bundle)
        }
    });
    if let Some(found) = found {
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
/// [`renderer_revision`]). Without trust it's withheld, saying it needs trust; with trust, one the repository lacks is an
/// error.
pub fn from_repository(repo: &Path, trust: bool, definition: &Value, revision: &str) -> Result<FromRepository> {
    let withheld = |revision: &str, why: String| FromRepository {
        revision: revision.to_owned(),
        withheld: Some(why),
    };
    // Without trust it's withheld wherever it is, its build included, so the repository isn't asked first: a host that
    // has none, such as the pull request workflow drawing saved documents, says the reason that holds rather than that
    // git failed.
    if !trust && crate::runtime::Runner::renderer_requires_trust(definition) {
        let named = bundle_of(definition);
        return Ok(withheld(
            revision,
            format!("The custom renderer {named} is repository code, so it needs --trust"),
        ));
    }
    if let Some(why) = unbuilt_revision(repo, definition, revision) {
        return Ok(withheld(revision, why));
    }
    // A renderer package in the working tree builds its renderer now if it isn't current. A build that fails draws
    // nothing stale.
    if revision == "working-tree"
        && definition["renderer"]["source"].is_string()
        && let Err(error) = crate::renderer_builds::build_once(repo, definition)
    {
        let named = bundle_of(definition);
        return Ok(withheld(revision, format!("The custom renderer {named} didn't build: {error}")));
    }
    let revision = match renderer_revision(repo, definition, revision) {
        Ok(revision) => revision,
        Err(error) if !trust => return Ok(withheld(revision, format!("{error:#}"))),
        Err(error) => return Err(error),
    };
    Ok(FromRepository { revision, withheld: None })
}

/// Why a definition's custom renderer at `revision` can't be drawn locally, when it's built by its package's command and
/// `revision` isn't the working tree: only the working tree's is built here.
fn unbuilt_revision(repo: &Path, definition: &Value, revision: &str) -> Option<String> {
    if revision == "working-tree" || !definition["renderer"]["source"].is_string() {
        return None;
    }
    let runner = crate::runtime::Runner::new(repo.to_path_buf(), false);
    let (package, source) = runner.renderer_source(definition["id"].as_str()?, revision).ok()??;
    let build = source.build?;
    Some(format!(
        "The custom renderer {package} is built by `{}`, and only the working tree's is built here, not {revision}'s; view it with --remote to draw with its CI artifact's renderer",
        build.display()
    ))
}

fn bundle_of(definition: &Value) -> &str {
    crate::renderer_source::named(definition)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn document(bundle: &str) -> Value {
        json!({"format": "projections.extraction", "provenance": {"definition": {"id": "flags", "renderer": {"bundle": bundle}}}})
    }

    #[test]
    fn without_trust_a_custom_renderer_is_withheld_for_trust_even_where_there_is_no_repository() {
        let directory = tempfile::tempdir().unwrap();
        let definition = json!({"id": "flags", "renderer": {"bundle": ".github/projections/flags/dist"}});
        let found = from_repository(directory.path(), false, &definition, &"a".repeat(40)).unwrap();
        let why = found.withheld.unwrap();
        assert_eq!(
            why,
            "The custom renderer .github/projections/flags/dist is repository code, so it needs --trust"
        );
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

    fn git(repo: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git").args(args).current_dir(repo).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn a_package_s_output_is_found_by_its_renderer_json() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("flags/renderer");
        built(&package.join("out"));
        std::fs::write(
            package.join("renderer.json"),
            json!({"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": [],
                "build": {"command": ["make"], "output": "out"}})
            .to_string(),
        )
        .unwrap();
        let document = json!({"format": "projections.extraction",
            "provenance": {"definition": {"id": "flags", "renderer": {"source": ".github/projections/flags/renderer"}}}});
        let found = locate(&document, None, Some(folder.path())).unwrap();
        assert_eq!(found, Some(package.join("out").canonicalize().unwrap()));
        assert_eq!(find_package(folder.path(), "elsewhere"), None);
    }

    #[test]
    fn a_package_s_single_document_is_laid_out_with_its_manifest() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("flags/renderer");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("page.html"), "<p>page</p>").unwrap();
        std::fs::write(
            package.join("renderer.json"),
            json!({"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": [], "output": "page.html"})
                .to_string(),
        )
        .unwrap();
        let found = find_package(folder.path(), ".github/projections/flags/renderer").unwrap();
        assert_eq!(std::fs::read_to_string(found.join("index.html")).unwrap(), "<p>page</p>");
        let manifest: Value = serde_json::from_slice(&std::fs::read(found.join("renderer.json")).unwrap()).unwrap();
        assert_eq!(manifest.get("output"), None);
        assert_eq!(manifest["name"], "flags");
    }

    #[test]
    fn a_renderer_its_package_builds_is_built_in_the_working_tree_and_never_drawn_stale() {
        let repo = tempfile::tempdir().unwrap();
        let repo = repo.path();
        git(repo, &["init", "--quiet", "--template="]);
        git(repo, &["config", "user.email", "test@example.com"]);
        git(repo, &["config", "user.name", "Test"]);
        let definition = json!({"id": "flags", "extractor": "repository-map", "renderer": {"source": "r"}});
        std::fs::create_dir_all(repo.join(".projections")).unwrap();
        crate::test_support::write(repo.join(".projections/flags/projection.json"), definition.to_string()).unwrap();
        std::fs::create_dir_all(repo.join("r/src")).unwrap();
        std::fs::write(repo.join("r/src/view.ts"), "export {}").unwrap();
        std::fs::write(repo.join("r/.gitignore"), "out/\n").unwrap();
        std::fs::write(
            repo.join("r/renderer.json"),
            json!({"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": [],
                "build": {"command": ["node", "build.js"], "output": "out"}})
            .to_string(),
        )
        .unwrap();
        let manifest = r#"{"format":"projections.renderer","version":0,"name":"flags","title":"Flags","handles":[]}"#;
        std::fs::write(
            repo.join("r/build.js"),
            format!(
                "const fs = require('fs'); fs.mkdirSync('out', {{recursive: true}}); fs.writeFileSync('out/index.html', '<p>built</p>'); fs.writeFileSync('out/renderer.json', '{manifest}')"
            ),
        )
        .unwrap();
        git(repo, &["add", "--all"]);
        git(repo, &["commit", "--quiet", "-m", "renderer"]);
        let commit = git(repo, &["rev-parse", "HEAD"]);

        // Another revision's isn't built here: with trust, the built-in renderer draws, saying why; without, the reason
        // is trust, as for any custom renderer.
        let past = from_repository(repo, true, &definition, &commit).unwrap();
        assert!(past.withheld.unwrap().contains("only the working tree's is built here"));
        let past_untrusted = from_repository(repo, false, &definition, &commit).unwrap();
        assert!(
            past_untrusted
                .withheld
                .unwrap()
                .ends_with("is repository code, so it needs --trust")
        );
        // Without trust nothing runs.
        let untrusted = from_repository(repo, false, &definition, "working-tree").unwrap();
        assert!(untrusted.withheld.unwrap().contains("needs --trust"));
        assert!(!repo.join("r/out").exists());
        // With trust the working tree's builds, and draws.
        let trusted = from_repository(repo, true, &definition, "working-tree").unwrap();
        assert_eq!((trusted.revision.as_str(), trusted.withheld), ("working-tree", None));
        assert_eq!(std::fs::read_to_string(repo.join("r/out/index.html")).unwrap(), "<p>built</p>");
        // A build that fails draws nothing, not the output an earlier build left.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(repo.join("r/build.js"), "console.error('broken'); process.exit(1)").unwrap();
        let failed = from_repository(repo, true, &definition, "working-tree").unwrap();
        let why = failed.withheld.unwrap();
        assert!(why.contains("didn't build") && why.contains("broken"), "{why}");
    }
}
