//! The Java and Kotlin sources an extraction scans: those `inputs.sources`
//! selects (files, folders or globs), or every `.java` and `.kt` file outside
//! test source sets, less any `inputs.exclude` matches.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, globs, strings};
use serde_json::Value;

/// The sources scanned without `inputs.sources`.
const DISCOVERED: [&str; 2] = ["**/*.java", "**/*.kt"];

fn source_file(path: &str) -> bool {
    path.ends_with(".java") || path.ends_with(".kt")
}

/// Whether `path` is in a test source set (`src/test`, `src/testFixtures`,
/// `src/integrationTest`) or a `test` or `tests` directory.
pub(crate) fn test_source(path: &str) -> bool {
    let directories = path.rsplit_once('/').map_or("", |(directories, _)| directories);
    directories
        .split('/')
        .any(|part| matches!(part, "test" | "tests" | "testFixtures") || part.ends_with("Test"))
}

/// Whether discovery scans `path`: a source file outside test source sets.
pub(crate) fn discovered(path: &str) -> bool {
    source_file(path) && !test_source(path)
}

fn glob(selection: &str) -> bool {
    selection.contains(['*', '?'])
}

/// The files one selection names: a glob's matches, a folder's sources, or a file.
fn selected(cx: &Context, files: &[String], selection: &str) -> Result<Vec<String>> {
    let trimmed = selection.trim_start_matches("./").trim_end_matches('/');
    if glob(trimmed) {
        if !cx.subject_matches(trimmed, files)? {
            return Ok(Vec::new());
        }
        let pattern = projections_extractor_sdk::glob(trimmed)?;
        return Ok(files.iter().filter(|f| source_file(f) && pattern.is_match(f)).cloned().collect());
    }
    // A revision without the file or folder (one before it was added) has no sources there.
    if !cx.subject_exists(trimmed)? {
        return Ok(Vec::new());
    }
    if cx.is_dir(trimmed)? {
        let prefix = if trimmed == "." { String::new() } else { format!("{trimmed}/") };
        return Ok(files.iter().filter(|f| f.starts_with(&prefix) && source_file(f)).cloned().collect());
    }
    ensure!(source_file(trimmed), "JPA source {trimmed} is not a .java or .kt file");
    Ok(vec![trimmed.to_owned()])
}

/// The repository-relative source files to scan, sorted.
pub fn select(cx: &Context, files: &[String], inputs: &Value) -> Result<Vec<String>> {
    let exclude = globs(inputs.get("exclude"), "JPA exclude")?;
    let mut chosen = match inputs.get("sources") {
        None => {
            // A revision without any Java or Kotlin (before the project began) has no entities.
            if !cx.subject_matches_any(&DISCOVERED, files)? {
                return Ok(Vec::new());
            }
            files.iter().filter(|f| discovered(f)).cloned().collect()
        }
        Some(value) => {
            let selections = match value {
                Value::String(selection) => vec![selection.clone()],
                other => strings(other, "JPA sources")?,
            };
            ensure!(!selections.is_empty(), "inputs.sources must name at least one file, folder or glob");
            let mut chosen = Vec::new();
            for selection in &selections {
                chosen.extend(selected(cx, files, selection)?);
            }
            chosen
        }
    };
    chosen.retain(|file| !exclude.iter().any(|pattern| pattern.is_match(file)));
    chosen.sort();
    chosen.dedup();
    Ok(chosen)
}
