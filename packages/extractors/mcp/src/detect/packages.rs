//! A package's own server, where no client configuration names one: a Node package's committed `bin`, or a uv-managed
//! Python package's script.

use super::{EntryPoint, MANIFESTS, directory_of, node_sdk};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// A Node package's server: its `bin` (the one named like the package or for MCP, else the first) when the package
/// depends on an MCP SDK and the bin's file is committed, run with `node` from the package's directory.
pub(super) fn node_bin(file: &str, files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Option<EntryPoint> {
    let manifest = projections_extractor_sdk::parse_json(&read(file)?).ok()?;
    node_sdk(&manifest)?;
    let package = manifest["name"].as_str().unwrap_or_default();
    let short = package.rsplit('/').next().unwrap_or(package);
    let bins: Vec<(String, &str)> = match &manifest["bin"] {
        Value::String(target) => vec![(short.to_owned(), target.as_str())],
        Value::Object(map) => {
            let mut bins: Vec<(String, &str)> = map
                .iter()
                .filter_map(|(name, target)| Some((name.clone(), target.as_str()?)))
                .collect();
            bins.sort_by_key(|(name, _)| (name != short && !name.contains("mcp"), name.clone()));
            bins
        }
        _ => vec![],
    };
    let directory = directory_of(file);
    let (name, target) = bins.into_iter().find(|(_, target)| {
        let target = target.trim_start_matches("./");
        files.iter().any(|listed| listed == &format!("{directory}{target}"))
    })?;
    let target = target.trim_start_matches("./");
    let mut inputs = json!({"command": ["node", target]});
    if !directory.is_empty() {
        inputs["directory"] = json!(directory.trim_end_matches('/'));
    }
    Some(EntryPoint {
        name: if name.is_empty() { "server".to_owned() } else { name },
        inputs,
        file: file.to_owned(),
        scripts: vec![format!("{directory}{target}")],
    })
}

/// A Python package's server: its first `[project.scripts]` entry, run with `uv run` from the package's directory,
/// when the package depends on the Python MCP SDK and has a `uv.lock`.
pub(super) fn python_script(file: &str, files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Option<EntryPoint> {
    let directory = directory_of(file);
    if !files.iter().any(|listed| listed == &format!("{directory}uv.lock")) {
        return None;
    }
    let text = read(file)?;
    if !MANIFESTS[0].sdk.is_match(&text) {
        return None;
    }
    let script = scripts(&text).into_iter().next()?;
    let mut inputs = json!({"command": ["uv", "run", script]});
    if !directory.is_empty() {
        inputs["directory"] = json!(directory.trim_end_matches('/'));
    }
    Some(EntryPoint {
        name: script.to_owned(),
        inputs,
        file: file.to_owned(),
        scripts: vec![],
    })
}

/// The names `[project.scripts]` declares, in order.
fn scripts(pyproject: &str) -> Vec<&str> {
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s*"?([A-Za-z0-9][A-Za-z0-9._-]*)"?\s*="#).expect("valid pattern"));
    let mut names = Vec::new();
    let mut inside = false;
    for line in pyproject.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == "[project.scripts]";
            continue;
        }
        if inside && let Some(captures) = ENTRY.captures(line) {
            names.extend(captures.get(1).map(|name| name.as_str()));
        }
    }
    names
}
