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

/// The argument that is the program the command runs, as declared, when it can be told and is a `source`:
///
/// - the executable itself when it is a path (`["./tools/flags.sh"]`), unless it is an installed launcher, a
///   declarable path in the `project` directory that isn't a source because the revision lacks it
///   (`./node_modules/.bin/tsx`); any other path that isn't a source (missing, or not declarable) means none;
/// - otherwise, the executable being an interpreter or launcher, its first operand (`["node", "extract.mjs"]`,
///   `["python3", "extract"]`), past any subcommand words: bare names, without `/` or `.` and not flags, that name nothing in the
///   `project` directory (`["go", "run", "./tools/gen"]`, `["npx", "tsx", "tools/x.ts"]`).
///
/// A flag before that operand means none (`["python3", "-m", "tools.extract", "config.yml"]`): which argument a flag
/// takes as its value can't be told. An operand that isn't a source is not the program, and nothing after it stands
/// in for it, so an input is never mistaken for the program.
fn program(arguments: &[&str], project: &Path, source: &impl Fn(&str) -> bool) -> Option<String> {
    let (executable, operands) = arguments.split_first()?;
    let present = |path: &str| project.join(path).exists();
    if crate::project::path_argument(executable) {
        let path = declared(executable);
        if source(&path) {
            return Some(path);
        }
        if !declarable(&path) || !present(&path) {
            return None;
        }
    }
    let word = |argument: &str| !argument.starts_with('-') && !argument.contains(['/', '.']) && !present(argument);
    let operand = operands.iter().find(|argument| !word(argument))?;
    let path = declared(operand);
    (!operand.starts_with('-') && source(&path)).then_some(path)
}

/// Whether a path argument can be declared as a source: a plain path relative to the project
/// (`artifact::plain_path`) of only ASCII letters, digits and `PATH_CHARACTERS`. An argument with any other
/// character, such as shell code (`["sh", "-c", ".github/projections/x/extract.sh|cat"]`), is not inferred to be one.
fn declarable(path: &str) -> bool {
    artifact::plain_path(path)
        && path
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || PATH_CHARACTERS.contains(character))
}

/// The characters besides ASCII letters and digits a path `init` infers from a command may have: none that a shell
/// gives a meaning (`|`, `>`, `;`, `$`, whitespace, quotes, globs).
const PATH_CHARACTERS: &str = "-_./@+,=%";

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
