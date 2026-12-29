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

/// Whether `program` is a bare name: one file name, with neither a directory, a drive (`C:tool`, drive-relative on
/// Windows) nor an extension (`elixir`, `npm`), which a search path finds, on Windows with one of
/// [`WINDOWS_EXTENSIONS`].
pub(crate) fn is_bare(program: &str) -> bool {
    !program.is_empty() && !has_directory(program) && !program.contains(':') && Path::new(program).extension().is_none()
}

/// The file `program` runs as from the search path `path`, if any: on `windows`, a bare name with each of
/// [`WINDOWS_EXTENSIONS`] in turn in each directory, and a name with an extension as it is; elsewhere, the name as it is.
/// On `windows`, a file Rust wouldn't start as found is passed over: one beside an `.exe` of its own name plus `.exe`
/// (`tool.cmd` beside `tool.cmd.exe`), which Rust tries first. With `excluded` (the examined repository and the
/// directory a process runs in), a relative directory of `path` is passed over, and so is a file that is, or whose
/// directory is, in one of `excluded`, as named or with its links resolved, or whose location can't be resolved; and
/// when one of `excluded` can't be resolved, nothing is found.
pub(in crate::runtime) fn search(program: &str, path: &std::ffi::OsStr, windows: bool, excluded: Option<&[&Path]>) -> Option<PathBuf> {
    let names: Vec<String> = if windows && is_bare(program) {
        WINDOWS_EXTENSIONS
            .iter()
            .map(|extension| format!("{program}.{extension}"))
            .collect()
    } else {
        vec![program.to_owned()]
    };
    let roots = match excluded {
        Some(excluded) => Some(roots(excluded)?),
        None => None,
    };
    std::env::split_paths(path)
        .filter(|directory| roots.is_none() || directory.is_absolute())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| {
            candidate.is_file()
                && !(windows && shadowed(candidate))
                && roots
                    .as_ref()
                    .is_none_or(|roots| candidate.is_absolute() && outside(candidate, roots))
        })
}

/// Whether `file`, found earlier, is still one the runner would start outside `excluded` ([`search`]): a file Rust
/// would start as it is, whose location is outside `excluded`. Elsewhere than Windows, always.
pub(crate) fn admissible(file: &Path, excluded: &[&Path]) -> bool {
    !cfg!(windows)
        || (file.is_absolute() && file.is_file() && !shadowed(file) && roots(excluded).is_some_and(|roots| outside(file, &roots)))
}

/// Each of `excluded` as given and with its links resolved, so a path is matched however it's named; `None` when one
/// can't be resolved, so nothing is found rather than something in it.
fn roots(excluded: &[&Path]) -> Option<Vec<PathBuf>> {
    let mut roots = Vec::new();
    for root in excluded {
        roots.push(root.to_path_buf());
        roots.push(root.canonicalize().ok()?);
    }
    Some(roots)
}

/// Whether `file` and its directory, as named and with their links resolved, are all outside `roots`; a file or a
/// directory whose links can't be resolved isn't.
fn outside(file: &Path, roots: &[PathBuf]) -> bool {
    let (Some(directory), Ok(resolved)) = (file.parent(), file.canonicalize()) else {
        return false;
    };
    let Ok(resolved_directory) = directory.canonicalize() else {
        return false;
    };
    [file, directory, &resolved, &resolved_directory]
        .iter()
        .all(|path| !roots.iter().any(|root| path.starts_with(root)))
}

/// Whether Rust would start another file than `file`, an absolute path: for one that doesn't end in `.exe`, Rust first
/// tries the path with `.exe` appended, and takes it if anything is there (a directory or a dangling link too), when it
/// then fails to start.
fn shadowed(file: &Path) -> bool {
    let name = file.to_string_lossy();
    !name.to_ascii_lowercase().ends_with(".exe") && std::fs::symlink_metadata(format!("{name}.exe")).is_ok()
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

/// What a batch file (`.bat`, `.cmd`) runs with on Windows, beside `environment`: `NoDefaultCurrentDirectoryInExePath`,
/// so `cmd.exe` never searches the directory it runs in for the bare commands the batch file runs (an npm shim's
/// `node`), and its `PATH` without relative directories or one in `excluded`, so it never finds them in the repository
/// either. Nothing for any other program, or elsewhere.
pub(crate) fn batch_environment(
    program: &str,
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
) -> Vec<(String, String)> {
    batch_environment_on(program, environment, excluded, cfg!(windows))
}

/// [`batch_environment`] as `windows` would, or not.
fn batch_environment_on(
    program: &str,
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
    windows: bool,
) -> Vec<(String, String)> {
    if !(windows && is_batch(program)) {
        return Vec::new();
    }
    let name = environment
        .keys()
        .find(|name| name.eq_ignore_ascii_case("PATH"))
        .cloned()
        .unwrap_or_else(|| "PATH".to_owned());
    let path = path_of(environment).unwrap_or_default();
    let kept: Vec<PathBuf> = match roots(excluded) {
        Some(roots) => std::env::split_paths(&path)
            .filter(|directory| {
                directory.is_absolute()
                    && directory.canonicalize().is_ok_and(|resolved| {
                        [directory.as_path(), resolved.as_path()]
                            .iter()
                            .all(|path| !roots.iter().any(|root| path.starts_with(root)))
                    })
            })
            .collect(),
        None => Vec::new(),
    };
    // A directory `PATH` can't hold (one with a `"` on Windows) leaves the batch file no search path rather than one
    // that may hold a directory it shouldn't search.
    let kept = match std::env::join_paths(kept) {
        Ok(kept) => kept.to_string_lossy().into_owned(),
        Err(_) => String::new(),
    };
    vec![("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()), (name, kept)]
}

/// Whether `program` runs as a batch file here: on Windows, one [`is_batch`] names. `projections doctor` and explore,
/// which run no repository code, never start one: what its own commands find isn't checked
/// ([`batch_environment`] keeps only directories outside the repository, not files they link into it).
pub(crate) fn runs_as_batch(program: &str) -> bool {
    cfg!(windows) && is_batch(program)
}

/// Whether `program` is a batch file as Windows reads its name: its extension `.bat` or `.cmd`, with the trailing dots
/// and spaces Windows drops from a file name (`tool.cmd.`) dropped first.
fn is_batch(program: &str) -> bool {
    let trimmed = program.trim_end_matches(['.', ' ']);
    Path::new(trimmed)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("bat") || extension.eq_ignore_ascii_case("cmd"))
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
