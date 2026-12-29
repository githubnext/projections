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

/// `argv` with its program as this platform runs it: on Windows, a bare name (`elixir`, `npm`) found on the process's
/// `PATH` ([`search`]) outside `excluded`, so a batch file is found as Windows finds it; anything else as it is, for
/// Rust's own lookup, which finds only `.exe` by a bare name and never searches the working directory.
pub(in crate::runtime) fn found_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
) -> std::borrow::Cow<'a, [String]> {
    resolve_bare(argv, environment, excluded, cfg!(windows))
}

/// [`found_bare`] as `windows` would, or not.
fn resolve_bare<'a>(
    argv: &'a [String],
    environment: &std::collections::BTreeMap<String, String>,
    excluded: &[&Path],
    windows: bool,
) -> std::borrow::Cow<'a, [String]> {
    let path = environment
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, path)| std::ffi::OsString::from(path));
    let found = argv
        .first()
        .filter(|program| windows && is_bare(program))
        .zip(path)
        .and_then(|(program, path)| search(program, &path, true, Some(excluded)));
    match found {
        Some(file) => std::iter::once(file.to_string_lossy().into_owned())
            .chain(argv[1..].iter().cloned())
            .collect::<Vec<_>>()
            .into(),
        None => std::borrow::Cow::Borrowed(argv),
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
