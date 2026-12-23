//! Whether the lockfile a definition reads has a version its extractor reads, checked as extracting the working tree
//! would read it, so doctor and explore say before it runs what would make it fail.

use super::item;
use crate::runtime::Runner;
use serde_json::Value;
use std::path::Path;

/// The working tree's files, relative to the project, as extracting it lists them; none, with a warning in `items`,
/// when Git can't list them.
pub(super) fn files(runner: &Runner, root: &Path, items: &mut Vec<Value>) -> Vec<String> {
    match crate::explore::project_files(runner, root) {
        Ok(files) => files,
        Err(error) => {
            items.push(item(
                "warn",
                "Definitions",
                format!("The working tree's files can't be listed, so no lockfile's version is checked: {error:#}"),
            ));
            Vec::new()
        }
    }
}

/// Why the lockfile `definition` reads, in the checkout at `root`, can't be read because of its version (a newer
/// `bun.lock` than its extractor reads, say): extracting the working tree fails with the same message. It reads what
/// extracting would, as [`as_extracting`] says.
pub(crate) fn unsupported(root: &Path, files: &[String], definition: &Value) -> Option<String> {
    as_extracting(root, files, definition, crate::extractors::unsupported_lockfile)
}

/// Why `definition`, in the checkout at `root`, can't tell which package manager's rules apply (lockfiles for several
/// package managers and no `packageManager` to choose between them, say): extracting the working tree fails with the
/// same message. It reads what extracting would, as [`as_extracting`] says.
pub(crate) fn undetected(root: &Path, files: &[String], definition: &Value) -> Option<String> {
    as_extracting(root, files, definition, crate::extractors::undetected_package_manager)
}

/// What `check` finds of `definition` in the checkout at `root`, reading what extracting would: among `files` (relative
/// to the project, as explore lists the working tree's, so an ignored lockfile isn't one), those in the definition's
/// scope, each a regular file no larger than an extractor reads.
fn as_extracting(
    root: &Path,
    files: &[String],
    definition: &Value,
    check: fn(&Value, &dyn Fn(&str) -> Option<String>) -> Option<String>,
) -> Option<String> {
    let project = crate::project::directory(root);
    let scope = crate::runtime::effective_scope(definition);
    let in_scope = |file: &str| match &scope {
        None => true,
        Some(scope) => crate::project::resolve(file).is_ok_and(|path| crate::runtime::scope::within(scope, &path)),
    };
    // Only an extractor that reads a lockfile reads at all, a few files each, so each is looked up as it is read.
    check(definition, &|path| {
        if !in_scope(path) || !files.iter().any(|file| file == path) {
            return None;
        }
        projections_extractor_sdk::read_source(&project, path).ok()
    })
}
