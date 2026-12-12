//! Whether a projection has uncommitted edits: its definition file, or a file
//! its definition declares (an extractor script, a comparator file, a renderer
//! bundle, their `sources`), differs from `HEAD`. A definition that isn't
//! committed at all is `new`: it has no committed version. An edited one has
//! a key that changes whenever its edits do, so a host that shows the committed
//! version for some edits (VS Code's Show committed) knows when they changed.

use std::{collections::BTreeMap, path::Path};

use serde_json::Value;

use super::{STATUS_LIMIT, StatusEntry, status_entries};
use crate::runtime::Runner;

/// A projection's uncommitted edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edits {
    /// `edited`, or `new` for a definition `HEAD` doesn't have.
    pub state: &'static str,
    /// Each touched file with its status and content hash, for an edited one.
    pub key: Option<String>,
}

/// The repository files a definition declares, repository-relative: its extractor script, comparator file, renderer
/// bundle and `sources`.
pub(crate) fn declared_files(definition: &Value) -> Vec<String> {
    let mut files: Vec<&str> = Vec::new();
    let extractor = &definition["extractor"];
    if extractor.is_object() {
        if let Some(script) = extractor["command"][1].as_str().filter(|script| !script.starts_with('-')) {
            files.push(script);
        }
        files.extend(strings(&extractor["sources"]));
    }
    let comparator = &definition["comparator"];
    match comparator {
        Value::String(file) => files.push(file),
        Value::Object(_) => {
            files.extend(comparator["file"].as_str());
            files.extend(strings(&comparator["sources"]));
        }
        _ => {}
    }
    let renderer = &definition["renderer"];
    if renderer.is_object() {
        files.extend(renderer["bundle"].as_str());
        files.extend(strings(&renderer["sources"]));
    }
    let mut paths: Vec<String> = files
        .into_iter()
        .filter_map(|path| crate::project::resolve(path).ok())
        .filter(|path| !path.is_empty())
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// The status entries a projection's edits are: its definition file's, and those of its declared files (or under them).
fn touched<'a>(definition: &str, files: &[String], status: &'a [StatusEntry]) -> Vec<&'a StatusEntry> {
    let paths: Vec<&str> = std::iter::once(definition).chain(files.iter().map(String::as_str)).collect();
    status
        .iter()
        .filter(|entry| {
            paths
                .iter()
                .any(|path| entry.path == *path || entry.path.starts_with(&format!("{path}/")))
        })
        .collect()
}

/// Each definition file in the project's working tree, repository-relative, by the ID it declares, with the
/// definition: every projection folder first, then flat files, the first file for an ID winning.
pub(crate) fn definition_files(root: &Path) -> BTreeMap<String, (String, Value)> {
    let mut found = BTreeMap::new();
    for directory in crate::project::directories() {
        let mut files = crate::layout::definition_files_on_disk(root, &directory);
        files.sort_by_key(|(_, layout)| *layout != crate::layout::Layout::Folder);
        for (path, _) in files {
            let Some(definition) = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            else {
                continue;
            };
            let (Some(id), Ok(relative)) = (definition["id"].as_str(), path.strip_prefix(root)) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            found.entry(id.to_owned()).or_insert((relative, definition));
        }
    }
    found
}

/// Each projection's uncommitted edits, by ID; projections without any are absent.
pub fn definition_edits(runner: &Runner, root: &Path) -> BTreeMap<String, Edits> {
    let definitions = definition_files(root);
    let mut edits = BTreeMap::new();
    if definitions.is_empty() {
        return edits;
    }
    let declared: BTreeMap<&str, Vec<String>> = definitions
        .iter()
        .map(|(id, (_, definition))| (id.as_str(), declared_files(definition)))
        .collect();
    let mut all: Vec<&str> = definitions.values().map(|(path, _)| path.as_str()).collect();
    all.extend(declared.values().flatten().map(String::as_str));
    all.sort_unstable();
    all.dedup();
    let mut arguments = vec!["status", "--porcelain=v1", "-z", "--untracked-files=all", "--"];
    arguments.extend(&all);
    let Ok(status) = runner.git(root, &arguments, None, STATUS_LIMIT) else {
        return edits;
    };
    let status = status_entries(&String::from_utf8_lossy(&status));
    let mut listing = vec!["ls-tree", "-r", "--name-only", "-z", "HEAD", "--"];
    listing.extend(definitions.values().map(|(path, _)| path.as_str()));
    // Without a `HEAD`, nothing is committed: every definition is new.
    let committed: Vec<String> = match runner.git(root, &listing, None, STATUS_LIMIT) {
        Ok(text) => String::from_utf8_lossy(&text)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect(),
        Err(_) => Vec::new(),
    };
    let hashes = hashes(runner, root, &status);
    for (id, (path, _)) in &definitions {
        if !committed.contains(path) {
            edits.insert(id.clone(), Edits { state: "new", key: None });
            continue;
        }
        let entries = touched(path, &declared[id.as_str()], &status);
        if entries.is_empty() {
            continue;
        }
        let mut lines: Vec<String> = entries
            .iter()
            .map(|entry| {
                format!(
                    "{}:{}:{}",
                    entry.path,
                    entry.code,
                    hashes.get(&entry.path).map(String::as_str).unwrap_or_default()
                )
            })
            .collect();
        lines.sort();
        edits.insert(
            id.clone(),
            Edits {
                state: "edited",
                key: Some(lines.join("\n")),
            },
        );
    }
    edits
}

/// What each changed file (not deleted) holds now, so an edits key changes with every save.
fn hashes(runner: &Runner, root: &Path, status: &[StatusEntry]) -> BTreeMap<String, String> {
    let mut present: Vec<&str> = status
        .iter()
        .filter(|entry| !entry.code.contains('D'))
        .map(|entry| entry.path.as_str())
        .collect();
    present.dedup();
    if present.is_empty() {
        return BTreeMap::new();
    }
    let mut arguments = vec!["hash-object", "--no-filters", "--"];
    arguments.extend(&present);
    let Ok(text) = runner.git_text(root, &arguments) else {
        return BTreeMap::new();
    };
    let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    if lines.len() != present.len() {
        return BTreeMap::new();
    }
    present
        .into_iter()
        .zip(lines)
        .map(|(path, hash)| (path.to_owned(), hash.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn a_definition_declares_its_scripts_comparator_and_renderer_files() {
        let definition = json!({
            "extractor": {"command": ["node", "tools/extract.mjs"], "sources": ["tools/lib"]},
            "comparator": {"file": "compare.comparator.yaml", "sources": ["tools/lib"]},
            "renderer": {"bundle": "renderer/dist", "sources": ["renderer/src"]},
        });
        assert_eq!(
            declared_files(&definition),
            [
                "compare.comparator.yaml",
                "renderer/dist",
                "renderer/src",
                "tools/extract.mjs",
                "tools/lib"
            ]
        );
        assert!(declared_files(&json!({"extractor": "typescript", "renderer": "graph"})).is_empty());
        assert!(
            declared_files(&json!({"extractor": {"command": ["tool", "--flag"]}})).is_empty(),
            "a flag isn't a script"
        );
    }

    #[test]
    fn edits_touch_the_definition_and_anything_under_a_declared_directory() {
        let status = status_entries(" M .projections/a/projection.json\0?? tools/lib/x.js\0 M other.txt\0");
        let files = vec!["tools/lib".to_owned()];
        let touched = touched(".projections/a/projection.json", &files, &status);
        assert_eq!(touched.len(), 2);
        assert!(touched.iter().all(|entry| entry.path != "other.txt"));
    }
}
