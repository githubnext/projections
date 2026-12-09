//! The sources `init --command` declares for an existing program, as the
//! starters declare theirs: its own code, so a change to the extractor
//! re-extracts (declared sources are part of the definition digest) and counts
//! in `check`'s scope.

use crate::artifact;
use serde_json::Value;
use std::path::Path;

/// The command's arguments that are the extractor's own code, as the definition declares them (relative to the
/// project, the command's working directory), in order and once each:
///
/// - the program: the first path argument (`crate::project::path_argument`), which the interpreter runs
///   (`["ruby", "tools/flags.rb"]`) or which runs itself (`["./tools/flags.sh"]`), when it is declarable (`declarable`)
///   and lies in the projection's own directory `own`, written yet or not, or names a file or directory in the
///   repository now;
/// - every later declarable path argument in `own`, where the program's helpers go. Later arguments elsewhere are what
///   the program reads (a configuration, a directory to scan), whose changes are the examined revision's, not the
///   extractor's.
///
/// A path inside another declared one is left out (`outermost`): the other already holds its files.
pub(super) fn command_sources(command: &Value, project: &Path, root: &Path, own: &str) -> Vec<String> {
    let mut paths = command
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|argument| crate::project::path_argument(argument))
        .map(declared);
    let owned = |path: &String| path.starts_with(&format!("{own}/"));
    // The first path argument is the program, declarable or not: a later one never stands in for it.
    let program = paths
        .next()
        .filter(|path| declarable(path) && (owned(path) || in_repository(&project.join(path), root)));
    let helpers = paths.filter(|path| declarable(path) && owned(path));
    outermost(program.into_iter().chain(helpers))
}

/// Whether a path argument can be declared as a source: a plain path relative to the project
/// (`artifact::plain_path`) without whitespace, which a path argument has only when it is shell code
/// (`["sh", "-c", ".github/projections/x/extract.sh --strict"]`) rather than a path.
fn declarable(path: &str) -> bool {
    artifact::plain_path(path) && !path.chars().any(char::is_whitespace)
}

/// `paths` in order, once each, without any inside another of them (`lib/schema` beside `lib`).
fn outermost(paths: impl Iterator<Item = String>) -> Vec<String> {
    let paths: Vec<String> = paths.collect();
    let inside = |path: &str, other: &str| path.strip_prefix(other).is_some_and(|rest| rest.starts_with('/'));
    let mut kept: Vec<String> = Vec::new();
    for path in &paths {
        if !kept.contains(path) && !paths.iter().any(|other| inside(path, other)) {
            kept.push(path.clone());
        }
    }
    kept
}

/// A path argument as a definition declares it: without leading `./` or a trailing `/`.
fn declared(argument: &str) -> String {
    let mut path = argument;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path.trim_end_matches('/').to_owned()
}

/// Whether `path` exists within the repository `root`, followed through symlinks.
fn in_repository(path: &Path, root: &Path) -> bool {
    match (path.canonicalize(), root.canonicalize()) {
        (Ok(path), Ok(root)) => path.starts_with(root),
        _ => false,
    }
}
