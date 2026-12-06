//! Code a package's public API imports that Git doesn't list: generated code (a Prisma client, GraphQL types) that a
//! build step writes and `.gitignore` leaves out, so no revision a sweep or comparison reads has it, however long the
//! working tree has had it.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::imports::{environment_file, specifiers};
use super::tsconfig;

/// Source files followed from the entry points at most.
const MOST_READ: usize = 2_000;

/// Extensions of the code a relative import may name, which the compiler resolves.
const CODE: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// Extensions of what else a relative import may name (styles, data, images, documents), which the extractor doesn't
/// read.
const OTHER: [&str; 22] = [
    "css", "scss", "sass", "less", "json", "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "html", "md", "mdx", "txt", "yaml",
    "yml", "graphql", "gql", "wasm",
];

/// What the package in `directory` (its manifest `manifest`) needs generated first: the first relative import its
/// entry points (`entries`, source files) reach, through the relative imports of the files they import, that reaches no
/// file Git lists (`tracked`). Its message names the script that generates it when the package's or the project's
/// manifest has one (`generate`, `codegen`, `prisma generate`).
pub(super) fn ungenerated(project: &Path, tracked: &[String], directory: &str, manifest: &Value, entries: &[String]) -> Option<Value> {
    let listed: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let mut queue: Vec<String> = entries.iter().filter(|file| listed.contains(file.as_str())).cloned().collect();
    let mut seen: BTreeSet<String> = queue.iter().cloned().collect();
    let mut read = 0;
    while let Some(file) = queue.pop() {
        read += 1;
        if read > MOST_READ {
            break;
        }
        let Ok(text) = std::fs::read_to_string(project.join(&file)) else {
            continue;
        };
        let parent = file.rsplit_once('/').map_or("", |(parent, _)| parent);
        for specifier in specifiers(&text)
            .iter()
            .filter(|specifier| specifier.starts_with("./") || specifier.starts_with("../"))
        {
            let Some(path) = tsconfig::join(parent, specifier) else {
                continue;
            };
            let Some(candidates) = candidates(&path) else {
                continue;
            };
            match candidates.iter().find(|candidate| listed.contains(candidate.as_str())) {
                Some(found) => {
                    if seen.insert(found.clone()) {
                        queue.push(found.clone());
                    }
                }
                None => {
                    let local = candidates.iter().any(|candidate| project.join(candidate).is_file());
                    return Some(need(project, directory, manifest, &path, &file, local));
                }
            }
        }
    }
    None
}

/// The files a relative import of `path` may resolve to, as the compiler resolves it; none for one of something
/// other than code (styles, data, images), which the extractor doesn't read.
fn candidates(path: &str) -> Option<Vec<String>> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some(extension) = CODE.iter().find(|extension| name.ends_with(*extension)) {
        // A module names its source by its output (`./types.js` for `types.ts`): the compiler reads the source, then a
        // declaration, before the output itself.
        let stem = &path[..path.len() - extension.len()];
        let declaration = match *extension {
            ".mjs" | ".mts" => ".d.mts",
            ".cjs" | ".cts" => ".d.cts",
            _ => ".d.ts",
        };
        return Some(
            tsconfig::with_source_extensions(path)
                .into_iter()
                .chain([format!("{stem}{declaration}"), path.to_owned()])
                .collect(),
        );
    }
    if name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| OTHER.contains(&extension.to_ascii_lowercase().as_str()))
    {
        return None;
    }
    Some(
        [
            "",
            ".ts",
            ".tsx",
            ".d.ts",
            ".mts",
            ".cts",
            ".js",
            ".jsx",
            ".mjs",
            ".cjs",
            "/index.ts",
            "/index.tsx",
            "/index.d.ts",
            "/index.js",
            "/index.jsx",
        ]
        .iter()
        .map(|suffix| format!("{path}{suffix}"))
        .collect(),
    )
}

/// The need of a package whose `file` imports `path`, which Git doesn't list; `local` when the working tree has it.
fn need(project: &Path, directory: &str, manifest: &Value, path: &str, file: &str, local: bool) -> Value {
    let root: Option<Value> = std::fs::read_to_string(project.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str(projections_extractor_sdk::without_bom(&text)).ok());
    let generates = |name: &str, command: &str| {
        let words = |text: &str| text.contains("generate") || text.contains("codegen");
        words(name) || words(command)
    };
    let script = [Some(manifest), root.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|manifest| manifest["scripts"].as_object())
        .flat_map(|scripts| scripts.iter())
        .find_map(|(name, command)| {
            command
                .as_str()
                .filter(|command| generates(name, command))
                .map(|command| (name, command))
        });
    let step = match script {
        Some((name, command)) => format!(" (its {name} script, `{command}`)"),
        None => String::new(),
    };
    let generated = if local {
        ", generated only in this working tree"
    } else {
        ", not generated yet"
    };
    let package = if directory.is_empty() { "the package" } else { directory };
    json!({"kind": "build", "message": format!(
        "its public API imports {path} (from {file}), which Git doesn't list{generated}: no revision a sweep or comparison reads has it, so {package} gets its own proposal, and needs a prepare step that generates it{step} in {}, which runs in each revision's workspace (with --trust)",
        environment_file())})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_import_resolves_to_code_files_only() {
        assert_eq!(candidates("src/styles.css"), None);
        assert_eq!(candidates("src/data.json"), None);
        let types = candidates("generated/types").unwrap();
        assert!(types.contains(&"generated/types.ts".to_owned()) && types.contains(&"generated/types/index.d.ts".to_owned()));
        // The source first, then its declaration, then the output.
        let module = candidates("generated/types.js").unwrap();
        assert_eq!(module.first().map(String::as_str), Some("generated/types.ts"));
        assert_eq!(&module[module.len() - 2..], ["generated/types.d.ts", "generated/types.js"]);
        let module = candidates("client.mjs").unwrap();
        assert_eq!(module.first().map(String::as_str), Some("client.mts"));
        assert!(module.contains(&"client.d.mts".to_owned()));
        assert!(candidates("src/component").unwrap().contains(&"src/component/index.jsx".to_owned()));
        // A dotted name that isn't an extension is still a module.
        assert!(candidates("src/v1.2-client").unwrap().contains(&"src/v1.2-client.ts".to_owned()));
        assert!(candidates("src/user.model").unwrap().contains(&"src/user.model.ts".to_owned()));
    }
}
