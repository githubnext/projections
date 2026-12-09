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
/// - every path argument (`crate::project::path_argument`) in the projection's own directory `own`, where its program and
///   helpers go, written yet or not;
/// - the program elsewhere: the first path argument, which the interpreter runs (`["ruby", "tools/flags.rb"]`) or
///   which runs itself (`["./tools/flags.sh"]`), when it names a file or directory in the repository. Later
///   arguments elsewhere are what the program reads (a configuration, a directory to scan), whose changes are the
///   examined revision's, not the extractor's.
pub(super) fn command_sources(command: &Value, project: &Path, root: &Path, own: &str) -> Vec<String> {
    let paths: Vec<String> = command
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|argument| crate::project::path_argument(argument))
        .map(declared)
        .filter(|path| artifact::plain_path(path))
        .collect();
    let owned = |path: &String| path.starts_with(&format!("{own}/"));
    let program = paths
        .first()
        .filter(|path| !owned(path) && in_repository(&project.join(path), root));
    let mut sources: Vec<String> = Vec::new();
    for path in program.into_iter().chain(paths.iter().filter(|path| owned(path))) {
        if !sources.contains(path) {
            sources.push(path.clone());
        }
    }
    sources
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
