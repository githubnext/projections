//! The sources `init --command` declares for an existing program, as the
//! starters declare theirs: its own code, so a change to the extractor
//! re-extracts (declared sources are part of the definition digest) and counts
//! in `check`'s scope.

use crate::artifact;
use serde_json::Value;
use std::path::Path;

/// The command's arguments that are the extractor's own code, as the definition declares them (relative to the
/// project, the command's working directory), in order and once each: its program (`program`) and every later path
/// argument (`crate::project::path_argument`) in the projection's own directory `own`, where its helpers go. Each is
/// declared only if it is declarable (`declarable`) and lies in `own`, written yet or not, or is one of the revision's
/// files or folders (`listed`, given a repository-relative path: tracked, or untracked and not ignored), so an installed
/// launcher (`node_modules/.bin/tsx`) never becomes a source the revision lacks. Arguments elsewhere other than the
/// program are what it reads (a configuration, a directory to scan), whose changes are the examined revision's, not
/// the extractor's. A path inside another declared one is left out (`outermost`): the other already holds its files.
pub(super) fn command_sources(command: &Value, project: &Path, own: &str, listed: impl Fn(&str) -> bool) -> Vec<String> {
    let arguments: Vec<&str> = command.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let owned = |path: &str| path == own || path.starts_with(&format!("{own}/"));
    let source = |path: &str| declarable(path) && (owned(path) || crate::project::resolve(path).is_ok_and(|resolved| listed(&resolved)));
    let program = program(&arguments, project, &source);
    let helpers = arguments
        .iter()
        .filter(|argument| crate::project::path_argument(argument))
        .map(|argument| declared(argument))
        .filter(|path| owned(path) && declarable(path));
    outermost(program.into_iter().chain(helpers))
}

/// The argument that is the program the command runs, as declared, when it can be told and is a `source`: the
/// executable itself when it is one (`["./tools/flags.sh"]`, `["./.github/projections/x/extract.sh"]`), and none when
/// it is a path to nothing in the `project` directory; otherwise, the executable being an interpreter on `PATH` or an
/// installed launcher (`./node_modules/.bin/tsx`, which the revision lacks), its first operand after any subcommand words
/// (`["node", "extract.mjs"]`, `["go", "run", "./tools/gen"]`, `["npx", "tsx", "tools/x.ts"]`). A word is a bare name,
/// without `/` or `.`. A flag before the operand ends the search with none (`["python3", "-m", "tools.extract",
/// "config.yml"]`): which argument a flag takes as its value can't be told, so no later input is mistaken for the
/// program. An operand that isn't a source is not one, and nothing after it stands in for it.
fn program(arguments: &[&str], project: &Path, source: &impl Fn(&str) -> bool) -> Option<String> {
    let (executable, operands) = arguments.split_first()?;
    if crate::project::path_argument(executable) {
        let path = declared(executable);
        if source(&path) {
            return Some(path);
        }
        if !project.join(&path).exists() {
            return None;
        }
    }
    let operand = operands
        .iter()
        .find(|argument| argument.starts_with('-') || argument.contains(['/', '.']))
        .filter(|argument| !argument.starts_with('-'))?;
    Some(declared(operand)).filter(|path| source(path))
}

/// Whether a path argument can be declared as a source: a plain path relative to the project
/// (`artifact::plain_path`) without whitespace, which an argument has only when it is shell code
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

/// An argument as a definition declares a path: without leading `./` or a trailing `/`.
fn declared(argument: &str) -> String {
    let mut path = argument;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path.trim_end_matches('/').to_owned()
}
