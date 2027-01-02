//! The renderer step for a renderer named by its package (`{source}`): its `renderer.json` is valid, its output is
//! there (built now, unless `projections check --static` asks for validation only, when its package builds it) with a
//! valid manifest, and committed output is newer than its sources.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde_json::Value;

use super::step;
use crate::{
    fixtures,
    renderer_source::{self, Location, MAX_SOURCE_BYTES, Output, RendererSource, SOURCE_FILE},
};

/// How deep the newest-source scan of committed output goes.
const SCAN_DEPTH: usize = 8;

const TITLE: &str = "Renderer";

fn fail(message: String) -> (Value, Option<PathBuf>) {
    (step("renderer", TITLE, "fail", message), None)
}

/// The renderer step for `definition`'s renderer package, and the bundle directory the renderer checks serve. With
/// `build`, a package that builds its output is built first; without it (`projections check --static`), output it hasn't
/// built yet is pending, and output older than its sources names the command that builds it.
pub(super) fn package_step(root: &Path, definition: &Value, build: bool) -> (Value, Option<PathBuf>) {
    let named = renderer_source::named(definition);
    let Ok(Some(Location::Package(package))) = renderer_source::location(definition) else {
        return fail(format!("The renderer package {named} leaves the repository"));
    };
    let source = match super::renderer::read_below(root, &renderer_source::join(&package, SOURCE_FILE), MAX_SOURCE_BYTES) {
        Err(_) => {
            return fail(format!(
                "The renderer package {package} has no {SOURCE_FILE}: it gives the renderer's manifest and its output (output) or the command that builds it (build)"
            ));
        }
        Ok(bytes) => match renderer_source::parse_bytes(&bytes) {
            Ok(source) => source,
            Err(error) => return fail(format!("{package}/{SOURCE_FILE} is invalid: {error:#}")),
        },
    };
    let name = source.manifest["name"].as_str().unwrap_or_default().to_owned();
    let output = renderer_source::join(&package, source.output_path());
    let label = format!("Custom renderer {name} ({package})");
    if let Some(command) = &source.build {
        let built = format!("{label}, built by `{}`", command.display());
        if build {
            if let Err(error) = crate::renderer_builds::build_once(root, definition) {
                return fail(format!("The custom renderer {name} ({package}) didn't build: {error}"));
            }
            return directory_step(root, &output, built);
        }
        if !root.join(&output).join("index.html").is_file() {
            return (
                step(
                    "renderer",
                    TITLE,
                    "skip",
                    format!(
                        "{label} isn't built yet: `{}` builds it into {output}, and projections test renderers builds and tests it",
                        command.display()
                    ),
                ),
                None,
            );
        }
        let (value, bundle) = directory_step(root, &output, built);
        if bundle.is_some() && stale(root, definition, &package, &output, &root.join(&output).join("index.html")) {
            let message = format!(
                "{label}. Its output {output} is older than its sources: `{}` builds it",
                command.display()
            );
            return (step("renderer", TITLE, "warn", message), bundle);
        }
        return (value, bundle);
    }
    match &source.output {
        Output::Directory(_) => {
            let (value, bundle) = directory_step(root, &output, label.clone());
            if bundle.is_some() && stale(root, definition, &package, &output, &root.join(&output).join("index.html")) {
                let message = format!("{label}. Its output {output} is older than its sources: rebuild it, and commit it");
                return (step("renderer", TITLE, "warn", message), bundle);
            }
            (value, bundle)
        }
        Output::Document(_) => document_step(root, definition, &source, &package, &output, label),
    }
}

/// A built directory with a valid manifest.
fn directory_step(root: &Path, output: &str, label: String) -> (Value, Option<PathBuf>) {
    let directory = root.join(output);
    if !directory.join("index.html").is_file() {
        return fail(format!("{label} has no output: {output} has no index.html"));
    }
    let manifest = super::renderer::read_below(root, &renderer_source::join(output, "renderer.json"), MAX_SOURCE_BYTES)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .map(|value| fixtures::renderer_manifest(&value));
    match manifest {
        Some(Ok(_)) => (step("renderer", TITLE, "pass", label), Some(directory)),
        Some(Err(error)) => fail(format!("{output}/renderer.json is invalid: {error:#}")),
        None => fail(format!("{label} has no valid manifest: {output} has no renderer.json")),
    }
}

/// A single HTML document, laid out with its package's manifest as a bundle in the per-user cache.
fn document_step(
    root: &Path,
    definition: &Value,
    source: &RendererSource,
    package: &str,
    output: &str,
    label: String,
) -> (Value, Option<PathBuf>) {
    let Ok(html) = super::renderer::read_below(root, output, super::constants::RENDERER_DOCUMENT_BYTES) else {
        return fail(format!("{label} has no output: {output} doesn't exist"));
    };
    let directory = match renderer_source::document_bundle(&html, &source.manifest_bytes()) {
        Ok(directory) => directory,
        Err(error) => {
            return fail(format!(
                "{label}: its document {output} couldn't be prepared for its checks: {error:#}"
            ));
        }
    };
    if stale(root, definition, package, output, &root.join(output)) {
        let message = format!("{label}. Its document {output} is older than its sources: regenerate it, and commit it");
        return (step("renderer", TITLE, "warn", message), Some(directory));
    }
    (
        step("renderer", TITLE, "pass", format!("{label}, the document {output}")),
        Some(directory),
    )
}

/// Whether committed output (`output`, repository-relative, last written as `built`'s modification time) is older than a
/// source: the definition's `sources`, else the package, less the output.
fn stale(root: &Path, definition: &Value, package: &str, output: &str, built: &Path) -> bool {
    let Ok(built) = fs::metadata(built).and_then(|metadata| metadata.modified()) else {
        return false;
    };
    let declared: Vec<String> = definition["renderer"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|path| crate::project::resolve(path).ok())
        .collect();
    let sources = if declared.is_empty() { vec![package.to_owned()] } else { declared };
    let except = root.join(output);
    sources
        .iter()
        .filter_map(|path| newest(&root.join(path), &except, SCAN_DEPTH))
        .any(|source| source > built)
}

/// The newest file's modification time under `path`, skipping `except`, dependencies and hidden entries.
fn newest(path: &Path, except: &Path, depth: usize) -> Option<SystemTime> {
    if path == except {
        return None;
    }
    let metadata = fs::symlink_metadata(path).ok()?;
    if metadata.is_file() {
        return metadata.modified().ok();
    }
    if !metadata.is_dir() || depth == 0 {
        return None;
    }
    fs::read_dir(path)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name() != "node_modules" && !entry.file_name().as_encoded_bytes().starts_with(b"."))
        .filter_map(|entry| newest(&entry.path(), except, depth - 1))
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MANIFEST: &str = r#"{"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": []}"#;

    fn package(root: &Path, fields: Value) -> Value {
        let mut source: Value = serde_json::from_str(MANIFEST).unwrap();
        source.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        fs::create_dir_all(root.join("r/src")).unwrap();
        fs::write(root.join("r/src/view.ts"), "export {}").unwrap();
        fs::write(root.join("r/renderer.json"), source.to_string()).unwrap();
        json!({"renderer": {"source": "r"}})
    }

    fn built(directory: &Path) {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("index.html"), "<p>built</p>").unwrap();
        fs::write(directory.join("renderer.json"), MANIFEST).unwrap();
    }

    #[test]
    fn committed_output_passes_and_warns_once_a_source_is_newer() {
        let root = tempfile::tempdir().unwrap();
        let definition = package(root.path(), json!({"output": "dist"}));
        built(&root.path().join("r/dist"));
        let (value, bundle) = package_step(root.path(), &definition, false);
        assert_eq!(
            (value["status"].as_str(), bundle),
            (Some("pass"), Some(root.path().join("r/dist"))),
            "{value}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.path().join("r/src/view.ts"), "export const edited = 1").unwrap();
        let (value, _) = package_step(root.path(), &definition, false);
        assert_eq!(value["status"], "warn", "{value}");
        assert!(value["message"].as_str().unwrap().contains("older than its sources"), "{value}");
    }

    #[test]
    fn a_single_document_is_checked_as_a_bundle_and_warns_once_a_source_is_newer() {
        let root = tempfile::tempdir().unwrap();
        let definition = package(root.path(), json!({"output": "page.html"}));
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.path().join("r/page.html"), "<p>page</p>").unwrap();
        let (value, bundle) = package_step(root.path(), &definition, false);
        assert_eq!(value["status"], "pass", "{value}");
        let bundle = bundle.unwrap();
        assert_eq!(fs::read_to_string(bundle.join("index.html")).unwrap(), "<p>page</p>");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.path().join("r/src/view.ts"), "export const edited = 1").unwrap();
        let (value, _) = package_step(root.path(), &definition, false);
        assert_eq!(value["status"], "warn", "{value}");
    }

    #[test]
    fn a_build_runs_only_when_asked_and_a_failed_one_fails() {
        let root = tempfile::tempdir().unwrap();
        let definition = package(root.path(), json!({"build": {"command": ["node", "build.js"], "output": "out"}}));
        fs::write(root.path().join("r/build.js"), "process.exit(1)").unwrap();
        // Validation alone never builds: output not built yet is pending, not a failure.
        let (value, bundle) = package_step(root.path(), &definition, false);
        assert_eq!((value["status"].as_str(), bundle), (Some("skip"), None), "{value}");
        assert!(
            value["message"]
                .as_str()
                .unwrap()
                .contains("isn't built yet: `node build.js` builds it into r/out, and projections test renderers builds and tests it"),
            "{value}"
        );
        let (value, _) = package_step(root.path(), &definition, true);
        assert_eq!(value["status"], "fail", "{value}");
        assert!(value["message"].as_str().unwrap().contains("didn't build"), "{value}");
        let manifest = MANIFEST.replace('\'', "\\'");
        fs::write(
            root.path().join("r/build.js"),
            format!("const fs = require('fs'); fs.mkdirSync('out', {{recursive: true}}); fs.writeFileSync('out/index.html', 'x'); fs.writeFileSync('out/renderer.json', '{manifest}')"),
        )
        .unwrap();
        let (value, bundle) = package_step(root.path(), &definition, true);
        assert_eq!(
            (value["status"].as_str(), bundle),
            (Some("pass"), Some(root.path().join("r/out"))),
            "{value}"
        );
        assert!(value["message"].as_str().unwrap().contains("built by `node build.js`"), "{value}");
        // Once built, validation checks the output, and names the build when a source is newer.
        let (value, _) = package_step(root.path(), &definition, false);
        assert_eq!(value["status"], "pass", "{value}");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.path().join("r/src/view.ts"), "export const edited = 1").unwrap();
        let (value, _) = package_step(root.path(), &definition, false);
        assert_eq!(value["status"], "warn", "{value}");
        assert!(value["message"].as_str().unwrap().contains("`node build.js` builds it"), "{value}");
    }

    #[cfg(unix)]
    #[test]
    fn a_renderer_json_that_is_a_link_is_never_read() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("r")).unwrap();
        std::os::unix::fs::symlink("/dev/zero", root.path().join("r/renderer.json")).unwrap();
        let (value, _) = package_step(root.path(), &json!({"renderer": {"source": "r"}}), false);
        assert_eq!(value["status"], "fail", "{value}");
    }

    #[test]
    fn an_invalid_or_missing_renderer_json_fails() {
        let root = tempfile::tempdir().unwrap();
        let (value, _) = package_step(root.path(), &json!({"renderer": {"source": "r"}}), true);
        assert!(value["message"].as_str().unwrap().contains("has no renderer.json"), "{value}");
        let definition = package(root.path(), json!({"output": "dist", "runtime": "react"}));
        let (value, _) = package_step(root.path(), &definition, true);
        assert_eq!(value["status"], "fail");
        assert!(value["message"].as_str().unwrap().contains("r/renderer.json is invalid"), "{value}");
    }
}
