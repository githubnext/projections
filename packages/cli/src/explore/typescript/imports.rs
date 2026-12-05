//! What a `typescript-public-api` proposal's packages import, and whether it is there to read: the repository's own
//! packages whose types aren't built yet, and entry points that export nothing.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::{entries, tsconfig};

/// A package of the repository: its directory and the code its manifest points importers at (its exports' targets,
/// `types`, `typings` and `main`), project-relative.
pub(super) struct Workspace {
    directory: String,
    targets: Vec<String>,
}

/// The repository's packages by name.
pub(super) fn workspace_packages(project: &Path, manifests: &[&String]) -> std::collections::BTreeMap<String, Workspace> {
    manifests
        .iter()
        .filter_map(|manifest| {
            let text = std::fs::read(project.join(manifest)).ok()?;
            let value: Value = serde_json::from_slice(&text).ok()?;
            let name = value["name"].as_str()?.to_owned();
            let directory = manifest
                .strip_suffix("package.json")
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_owned();
            let (exports, _) = entries::exports(&text, &directory);
            let mut targets: Vec<String> = exports
                .iter()
                .filter(|export| !export.wildcard())
                .flat_map(|export| export.targets.clone())
                .collect();
            targets.extend(
                ["types", "typings", "main"]
                    .iter()
                    .filter_map(|field| tsconfig::join(&directory, value[*field].as_str()?)),
            );
            Some((name, Workspace { directory, targets }))
        })
        .collect()
}

/// Source files read for an import of an unbuilt package at most.
const MOST_READ: usize = 2_000;

/// What the package in `directory` (its manifest `manifest`), read with `tsconfig`, needs built first: each package of
/// the repository (`workspace`) it depends on and its sources import, whose types aren't there to read because none of
/// the files its manifest points at exist yet (build output that isn't committed), unless `tsconfig` maps it to its
/// sources with `compilerOptions.paths`.
pub(super) fn unbuilt(
    project: &Path,
    files: &[String],
    workspace: &std::collections::BTreeMap<String, Workspace>,
    directory: &str,
    manifest: &Value,
    tsconfig: Option<&str>,
) -> Vec<Value> {
    let mapped = tsconfig
        .and_then(|path| tsconfig::Tsconfig::read(project, path))
        .map(|config| config.paths)
        .unwrap_or_default();
    let missing: Vec<(&String, &Workspace)> = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
        .iter()
        .filter_map(|field| manifest[*field].as_object())
        .flat_map(|dependencies| dependencies.keys())
        .collect::<BTreeSet<&String>>()
        .into_iter()
        .filter(|name| manifest["name"].as_str() != Some(name.as_str()))
        .filter(|name| {
            !mapped.iter().any(|key| {
                key == *name
                    || key.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with('/'))
                    || key.strip_suffix('*').is_some_and(|prefix| name.starts_with(prefix))
            })
        })
        .filter_map(|name| Some((name, workspace.get(name)?)))
        .filter(|(_, package)| {
            !package.targets.is_empty()
                && !package
                    .targets
                    .iter()
                    .flat_map(|target| entries::discoverable(target))
                    .any(|file| project.join(file).is_file())
        })
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let sources: Vec<String> = files
        .iter()
        .filter(|file| directory.is_empty() || file.starts_with(&format!("{directory}/")))
        .filter(|file| tsconfig::source(file))
        .take(MOST_READ)
        .filter_map(|file| std::fs::read_to_string(project.join(file)).ok())
        .collect();
    missing
        .into_iter()
        .filter(|(name, _)| {
            let quoted = ['"', '\''].map(|quote| (format!("{quote}{name}{quote}"), format!("{quote}{name}/")));
            sources
                .iter()
                .any(|text| quoted.iter().any(|(whole, deep)| text.contains(whole.as_str()) || text.contains(deep.as_str())))
        })
        .map(|(name, package)| {
            json!({"kind": "build", "message": format!(
                "its sources import {name}, a package of this repository whose types aren't built ({} doesn't exist yet): build {} first, or map {name} to its sources with compilerOptions.paths in {}",
                package.targets[0],
                if package.directory.is_empty() { "it" } else { package.directory.as_str() },
                tsconfig.unwrap_or("its tsconfig"))})
        })
        .collect()
}

/// A line comment or block comment.
static COMMENTS: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?s)/\*.*?\*/|//[^\n]*").ok());
/// `export {}`, which only makes a file a module.
static EMPTY_EXPORT: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"export\s*\{\s*\}\s*;?").ok());

/// Whether the source `file` exports nothing but says it is a module: `export {}` and comments alone.
pub(super) fn placeholder_module(project: &Path, file: &str) -> bool {
    let (Some(comments), Some(empty)) = (COMMENTS.as_ref(), EMPTY_EXPORT.as_ref()) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(project.join(file)) else {
        return false;
    };
    let code = comments.replace_all(&text, "");
    empty.is_match(&code) && empty.replace_all(&code, "").trim().is_empty()
}
