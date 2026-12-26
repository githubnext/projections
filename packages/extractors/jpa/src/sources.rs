//! The Java and Kotlin sources an extraction scans: those `inputs.sources`
//! selects (files, folders or globs), or every `.java` and `.kt` file outside
//! test source sets, less any `inputs.exclude` matches.

use crate::options::{check_exclude, check_sources};
use anyhow::Result;
use projections_extractor_sdk::{Context, Diagnostic, fail};

/// The sources scanned without `inputs.sources`.
pub(crate) const DISCOVERED: [&str; 2] = ["**/*.java", "**/*.kt"];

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
            // A declared one the revision lacks is a missing input even when another is there.
            cx.missing_input(trimmed);
            return Ok(Vec::new());
        }
        let pattern =
            projections_extractor_sdk::glob(trimmed).map_err(|error| crate::options::invalid(crate::options::INVALID_SOURCES, &error))?;
        return Ok(files.iter().filter(|f| source_file(f) && pattern.is_match(f)).cloned().collect());
    }
    // A revision without the file or folder (one before it was added) has no sources there.
    if !cx.subject_exists(trimmed)? {
        cx.missing_input(trimmed);
        return Ok(Vec::new());
    }
    if cx.is_dir(trimmed)? {
        let prefix = if trimmed == "." { String::new() } else { format!("{trimmed}/") };
        return Ok(files.iter().filter(|f| f.starts_with(&prefix) && source_file(f)).cloned().collect());
    }
    if !source_file(trimmed) {
        return Err(fail(
            "inputs.sources names a file that isn't a Java or Kotlin source: name .java or .kt files, folders or globs",
            Some(Diagnostic::new("Not a .java or .kt file").at(trimmed, None)),
        ));
    }
    Ok(vec![trimmed.to_owned()])
}

/// The repository-relative source files to scan among `files`, sorted: those the selections `sources`
/// ([`crate::Options::sources`]) name, or discovery finds without them, less those the globs `exclude` match. Both are
/// checked first, as `inputs.sources` and `inputs.exclude` are.
pub fn select(cx: &Context, files: &[String], sources: Option<&[String]>, exclude: &[String]) -> Result<Vec<String>> {
    let excluded = check_exclude(exclude)?;
    let mut chosen = match sources {
        // The subject is then the sources that declare an entity, which the extraction anchors once they are mapped.
        None => files.iter().filter(|f| discovered(f)).cloned().collect(),
        Some(selections) => {
            check_sources(selections)?;
            let mut chosen = Vec::new();
            for selection in selections {
                chosen.extend(selected(cx, files, selection)?);
            }
            chosen
        }
    };
    chosen.retain(|file| !excluded(file));
    chosen.sort();
    chosen.dedup();
    Ok(chosen)
}
