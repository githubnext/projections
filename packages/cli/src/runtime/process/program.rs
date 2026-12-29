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

/// Whether `program` names a path with a directory in it, by this platform's separators (`.venv/bin/python`, or
/// `.venv\Scripts\python.exe` on Windows): one found from where it runs, not on `PATH`.
pub(in crate::runtime) fn has_directory(program: &str) -> bool {
    program.chars().any(std::path::is_separator)
}

/// The extensions a bare name is found with on Windows, in the order they're tried: `PATHEXT`'s usual order, pinned so
/// the inherited `PATHEXT` doesn't change which file runs. Batch files (`.bat`, `.cmd`), such as `elixir.bat` and
/// `npm.cmd`, run through Rust's own spawning, which escapes each argument for `cmd.exe`.
pub(in crate::runtime) const WINDOWS_EXTENSIONS: [&str; 4] = ["com", "exe", "bat", "cmd"];

/// Whether `program` is a bare name, with neither a directory nor an extension (`elixir`, `npm`): one a search path
/// finds, on Windows with one of [`WINDOWS_EXTENSIONS`].
pub(in crate::runtime) fn is_bare(program: &str) -> bool {
    !has_directory(program) && Path::new(program).extension().is_none()
}

/// The file `program` runs as from the search path `path`, if any: on `windows`, a bare name with each of
/// [`WINDOWS_EXTENSIONS`] in turn in each directory, and a name with an extension as it is; elsewhere, the name as it is.
/// With `excluded` (the examined repository and the directory a process runs in), a relative directory of `path` and a
/// file in one of `excluded` are passed over, so the repository can't plant a program the runner finds.
pub(in crate::runtime) fn search(program: &str, path: &std::ffi::OsStr, windows: bool, excluded: Option<&[&Path]>) -> Option<PathBuf> {
    let names: Vec<String> = if windows && is_bare(program) {
        WINDOWS_EXTENSIONS
            .iter()
            .map(|extension| format!("{program}.{extension}"))
            .collect()
    } else {
        vec![program.to_owned()]
    };
    // Each excluded directory as given and with its links resolved, so a file is passed over however it's named.
    let excluded: Option<Vec<PathBuf>> =
        excluded.map(|excluded| excluded.iter().flat_map(|path| [path.to_path_buf(), canonical(path)]).collect());
    std::env::split_paths(path)
        .filter(|directory| excluded.is_none() || directory.is_absolute())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| {
            candidate.is_file()
                && excluded.as_ref().is_none_or(|excluded| {
                    let resolved = canonical(candidate);
                    !excluded
                        .iter()
                        .any(|excluded| candidate.starts_with(excluded) || resolved.starts_with(excluded))
                })
        })
}

/// `path` with its links resolved, or as it is when it can't be.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The search path an environment gives a process: its `PATH`, however Windows spells the name.
pub(in crate::runtime) fn path_of(environment: &std::collections::BTreeMap<String, String>) -> Option<std::ffi::OsString> {
    environment
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, path)| std::ffi::OsString::from(path))
}

/// The program a process starts for `program`, which runs with the search path `path` and must never run a program in
/// `excluded` (the examined repository and the directory it runs in): on Windows, a bare name is found on `path` with
/// its extension, outside `excluded` and relative directories ([`search`]), as an absolute path, and fails, saying why,
/// when no such file is there, so the system's own lookup never runs; any other name is as given, for the system's
/// lookup, as before.
pub(crate) fn located(program: &str, path: Option<&std::ffi::OsStr>, excluded: &[&Path]) -> std::io::Result<String> {
    located_on(program, path, excluded, cfg!(windows))
}

/// [`located`] as `windows` would, or not.
fn located_on(program: &str, path: Option<&std::ffi::OsStr>, excluded: &[&Path], windows: bool) -> std::io::Result<String> {
    if !(windows && is_bare(program)) {
        return Ok(program.to_owned());
    }
    let path = path.unwrap_or_default();
    if let Some(found) = search(program, path, true, Some(excluded)) {
        return Ok(found.to_string_lossy().into_owned());
    }
    let message = if search(program, path, true, None).is_some() {
        format!(
            "{program} is on PATH only inside the examined repository, in the directory it runs in or in a relative directory, which the runner never starts a program from: install it elsewhere on PATH"
        )
    } else {
        format!("{program} isn't on PATH, as {program}.com, .exe, .bat or .cmd")
    };
    Err(std::io::Error::new(std::io::ErrorKind::NotFound, message))
}

/// [`search`] for a program a process the runner starts runs, outside `excluded` on Windows ([`located`]); elsewhere
/// the system's own `PATH` lookup, as before.
pub(crate) fn spawned(program: &str, path: &std::ffi::OsStr, excluded: &[&Path]) -> Option<PathBuf> {
    search(program, path, cfg!(windows), cfg!(windows).then_some(excluded))
}

/// `argv` with its program [`located`] on the `PATH` of `environment`, outside `excluded`.
pub(in crate::runtime) fn found_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
) -> std::io::Result<std::borrow::Cow<'a, [String]>> {
    resolve_bare(argv, environment, excluded, cfg!(windows))
}

/// [`found_bare`] as `windows` would, or not.
fn resolve_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
    windows: bool,
) -> std::io::Result<std::borrow::Cow<'a, [String]>> {
    let Some(program) = argv.first().filter(|program| windows && is_bare(program)) else {
        return Ok(std::borrow::Cow::Borrowed(argv));
    };
    let found = located_on(program, path_of(environment).as_deref(), excluded, windows)?;
    Ok(std::iter::once(found).chain(argv[1..].iter().cloned()).collect::<Vec<_>>().into())
}

/// What `cmd.exe` gets to run a batch file (`.bat`, `.cmd`) on Windows: `NoDefaultCurrentDirectoryInExePath`, so a
/// bare command the batch file runs (an npm shim's `node`) is searched for on its `PATH` only, never first in the
/// directory it runs in.
pub(crate) fn batch_variable(program: &str) -> Option<(&'static str, &'static str)> {
    batch_variable_on(program, cfg!(windows))
}

/// [`batch_variable`] as `windows` would, or not.
fn batch_variable_on(program: &str, windows: bool) -> Option<(&'static str, &'static str)> {
    let extension = Path::new(program).extension()?.to_string_lossy().to_ascii_lowercase();
    (windows && matches!(extension.as_str(), "bat" | "cmd")).then_some(("NoDefaultCurrentDirectoryInExePath", "1"))
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
