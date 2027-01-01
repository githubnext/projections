//! Where a process's program is found.

use std::path::{Path, PathBuf};

/// `program` as found from `cwd`, where it runs: a relative path with a directory in it (`.venv/bin/python`) is joined to
/// `cwd`, since Windows would otherwise look for it from this process's directory. Any other is unchanged.
pub(super) fn found_from(cwd: &Path, program: &str) -> PathBuf {
    let path = Path::new(program);
    if cwd.is_absolute() && path.is_relative() && has_directory(program) {
        cwd.join(path)
    } else {
        path.to_path_buf()
    }
}

// The search itself is the extractor SDK's, which an extractor finds its Git with too: one set of rules.
pub(crate) use projections_extractor_sdk::programs::is_bare;
use projections_extractor_sdk::programs::is_batch;
pub(in crate::runtime) use projections_extractor_sdk::programs::{has_directory, search};

/// The search path an environment gives a process: the `PATH` it sees ([`projections_extractor_sdk::programs::path_of`]).
pub(crate) fn path_of(environment: &std::collections::BTreeMap<String, String>) -> Option<std::ffi::OsString> {
    projections_extractor_sdk::programs::path_of(environment, cfg!(windows))
}

/// The name a process's `PATH` is set by beside `environment`: on `windows`, the spelling it sees ([`path_of`]), which a
/// later one would replace; elsewhere `PATH`.
fn path_name(environment: &std::collections::BTreeMap<String, String>, windows: bool) -> String {
    environment
        .keys()
        .rfind(|name| windows && name.eq_ignore_ascii_case("PATH"))
        .cloned()
        .unwrap_or_else(|| "PATH".to_owned())
}

/// Whether `program` is found on a search path rather than started as written: a name with no directory, and on
/// `windows` no drive (`C:tool`).
fn on_path(program: &str, windows: bool) -> bool {
    !program.is_empty() && !has_directory(program) && !(windows && program.contains(':'))
}

/// The program a process starts for `program`, which runs with the search path `path`: a name without a directory is
/// found on `path` as the user's shell finds it, by its absolute path ([`found_on`]), failing, saying why, when no such
/// file is there, so the system's own lookup never runs. A path is as given.
pub(crate) fn located(program: &str, path: Option<&std::ffi::OsStr>) -> std::io::Result<String> {
    located_on(program, path, cfg!(windows))
}

/// [`located`] as `windows` would, or not.
fn located_on(program: &str, path: Option<&std::ffi::OsStr>, windows: bool) -> std::io::Result<String> {
    if !on_path(program, windows) {
        return Ok(program.to_owned());
    }
    let path = path.unwrap_or_default();
    if let Some(found) = search(program, path, windows, Some(&[])) {
        // A path that isn't Unicode can't be kept as is in the argv; changing it could name another file.
        return found.into_os_string().into_string().map_err(|found| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "{program} is at {}, a path the runner can't start a program from",
                    std::path::Path::new(&found).display()
                ),
            )
        });
    }
    // Why, from absolute directories alone, so it never depends on where the CLI itself runs: a relative one would be
    // read from there, not from where the command runs.
    let relative = std::env::split_paths(path).any(|directory| !directory.is_absolute());
    let message = if relative {
        format!(
            "{program} isn't on PATH outside its relative directories, which the runner never searches: name the directory by its absolute path"
        )
    } else if windows && is_bare(program) {
        format!("{program} isn't on PATH, as {program}.com, .exe, .bat or .cmd")
    } else {
        format!("{program} isn't on PATH")
    };
    Err(std::io::Error::new(std::io::ErrorKind::NotFound, message))
}

/// [`search`] for a program a process runs: on `PATH` as the user's shell finds it, outside relative directories, an
/// empty one included, by its absolute path; on Windows a bare name with its extension
/// ([`projections_extractor_sdk::programs::WINDOWS_EXTENSIONS`]).
pub(crate) fn found_on(program: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    search(program, path, cfg!(windows), Some(&[]))
}

/// `argv` as it runs when it is the runner's `own` program (its `git`, a container engine): on `windows`, a bare name
/// as the `.exe` it is installed as, so a batch file of the name never runs in its place. Any other as it is.
pub(in crate::runtime) fn own_program(argv: &[String], own: bool, windows: bool) -> std::borrow::Cow<'_, [String]> {
    match argv.first() {
        Some(program) if own && windows && is_bare(program) => std::iter::once(format!("{program}.exe"))
            .chain(argv[1..].iter().cloned())
            .collect::<Vec<_>>()
            .into(),
        _ => argv.into(),
    }
}

/// `argv` with its program [`located`] on the `PATH` of `environment`.
pub(in crate::runtime) fn found_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
) -> std::io::Result<std::borrow::Cow<'a, [String]>> {
    resolve_bare(argv, environment, cfg!(windows))
}

/// [`found_bare`] as `windows` would, or not.
fn resolve_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
    windows: bool,
) -> std::io::Result<std::borrow::Cow<'a, [String]>> {
    let Some(program) = argv.first() else {
        return Ok(std::borrow::Cow::Borrowed(argv));
    };
    let path = projections_extractor_sdk::programs::path_of(environment, windows);
    let found = located_on(program, path.as_deref(), windows)?;
    if found == *program {
        return Ok(std::borrow::Cow::Borrowed(argv));
    }
    Ok(std::iter::once(found).chain(argv[1..].iter().cloned()).collect::<Vec<_>>().into())
}

/// Whether `program` runs as a batch file here: on Windows, one [`is_batch`] names. `projections doctor` and explore
/// never start one to ask what it reports about itself.
pub(crate) fn runs_as_batch(program: &str) -> bool {
    cfg!(windows) && is_batch(program)
}

/// What a batch file (`.bat`, `.cmd`) runs with on Windows, beside `environment`: `NoDefaultCurrentDirectoryInExePath`,
/// so `cmd.exe` never searches the directory it runs in for the bare commands the batch file runs (an npm shim's
/// `node`), and its `PATH` without relative directories, as the runner searches it. Nothing for any other program, or
/// elsewhere.
pub(crate) fn batch_environment(program: &str, environment: &std::collections::BTreeMap<String, String>) -> Vec<(String, String)> {
    batch_environment_on(program, environment, cfg!(windows))
}

/// [`batch_environment`] as `windows` would, or not.
fn batch_environment_on(program: &str, environment: &std::collections::BTreeMap<String, String>, windows: bool) -> Vec<(String, String)> {
    if !(windows && is_batch(program)) {
        return Vec::new();
    }
    vec![
        ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
        absolute_path_on(environment, windows),
    ]
}

/// The `PATH` a batch file runs with, beside `environment`: its absolute directories that exist, in order, so the commands it runs
/// by a bare name are never found in a relative directory, read from where it runs.
pub(super) fn absolute_path_on(environment: &std::collections::BTreeMap<String, String>, windows: bool) -> (String, String) {
    let name = path_name(environment, windows);
    let path = projections_extractor_sdk::programs::path_of(environment, windows).unwrap_or_default();
    let kept: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|directory| directory.is_absolute() && directory.canonicalize().is_ok())
        .collect();
    // A directory `PATH` can't hold (one with a `"` on Windows) leaves the program no search path rather than one that
    // may hold a directory it shouldn't search.
    let kept = match std::env::join_paths(kept) {
        Ok(kept) => kept.to_string_lossy().into_owned(),
        Err(_) => String::new(),
    };
    // With nothing kept, a search path that searches nothing, never an empty one, which Unix reads as where it runs.
    (name, projections_extractor_sdk::programs::or_no_search_path(kept))
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "checkout_tests.rs"]
mod checkout_tests;
