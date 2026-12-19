//! The TypeScript files an extraction reads: those `inputs.sources` selects (files, folders or globs), or every
//! TypeScript file outside tests, dependencies and build output.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, strings};
use serde_json::Value;

/// The files read without `inputs.sources`, as globs, outside [`IGNORED`] folders and test files.
pub const DISCOVERED: [&str; 3] = ["**/*.ts", "**/*.mts", "**/*.cts"];

/// Folders whose controllers describe no application of the repository's: dependencies, build output, tests, fixtures
/// and examples.
pub const IGNORED: [&str; 14] = [
    "node_modules",
    "dist",
    "build",
    "out",
    "coverage",
    "test",
    "tests",
    "__tests__",
    "__mocks__",
    "e2e",
    "fixtures",
    "examples",
    "vendor",
    "tmp",
];

/// Whether `path` is TypeScript source: `.ts`, `.mts` or `.cts`, not a declaration file.
pub fn source_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".ts", ".mts", ".cts"].iter().any(|extension| name.ends_with(extension))
        && ![".d.ts", ".d.mts", ".d.cts"].iter().any(|extension| name.ends_with(extension))
}

/// Whether `path` is a test file: `*.spec.ts`, `*.test.ts`, `*.e2e-spec.ts`.
pub fn test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".spec.", ".test.", ".e2e-spec."].iter().any(|kind| name.contains(kind))
}

/// Whether `path` is under a folder [`IGNORED`] names.
pub fn ignored(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|folder| IGNORED.contains(&folder))
}

/// Whether discovery reads `path`: TypeScript source outside tests and ignored folders.
pub fn discovered(path: &str) -> bool {
    source_file(path) && !test_file(path) && !ignored(path)
}

fn glob(selection: &str) -> bool {
    selection.contains(['*', '?'])
}

/// The files one selection names: a glob's matches, a folder's TypeScript files, or a file.
fn selected(cx: &Context, files: &[String], selection: &str) -> Result<Vec<String>> {
    let trimmed = selection.trim_start_matches("./").trim_end_matches('/');
    if glob(trimmed) {
        if !cx.subject_matches(trimmed, files)? {
            return Ok(Vec::new());
        }
        let pattern = projections_extractor_sdk::glob(trimmed)?;
        return Ok(files.iter().filter(|f| source_file(f) && pattern.is_match(f)).cloned().collect());
    }
    // A revision without the file or folder (one before it was added) has nothing there.
    if !cx.subject_exists(trimmed)? {
        return Ok(Vec::new());
    }
    if cx.is_dir(trimmed)? {
        let prefix = if trimmed == "." { String::new() } else { format!("{trimmed}/") };
        return Ok(files
            .iter()
            .filter(|f| f.starts_with(&prefix) && source_file(f) && !test_file(f) && !ignored(&f[prefix.len()..]))
            .cloned()
            .collect());
    }
    ensure!(source_file(trimmed), "{trimmed} is not a TypeScript file (.ts, .mts or .cts)");
    Ok(vec![trimmed.to_owned()])
}

/// The files to read, sorted.
pub fn select(cx: &Context, inputs: &Value) -> Result<Vec<String>> {
    let files = cx.files()?;
    let mut chosen = match inputs.get("sources") {
        None => files.iter().filter(|f| discovered(f)).cloned().collect(),
        Some(value) => {
            let selections = match value {
                Value::String(selection) => vec![selection.clone()],
                other => strings(other, "inputs.sources")?,
            };
            ensure!(!selections.is_empty(), "inputs.sources must name at least one file, folder or glob");
            let mut chosen = Vec::new();
            for selection in &selections {
                chosen.extend(selected(cx, files, selection)?);
            }
            chosen
        }
    };
    chosen.sort();
    chosen.dedup();
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::discovered;

    #[test]
    fn discovery_reads_application_source_only() {
        assert!(discovered("src/orders/orders.controller.ts"));
        assert!(discovered("apps/api/src/main.mts"));
        assert!(!discovered("src/orders/orders.controller.spec.ts"));
        assert!(!discovered("test/app.e2e-spec.ts"));
        assert!(!discovered("node_modules/@nestjs/common/index.d.ts"));
        assert!(!discovered("dist/orders/orders.controller.js"));
        assert!(!discovered("src/types.d.ts"));
        assert!(!discovered("src/__tests__/orders.ts"));
    }
}
