//! Where a tool named without a directory is found ([`Lookup`]): as the runner finds the programs it starts
//! ([`crate::programs`]), by its absolute path on `PATH`, never by the system's own lookup, which searches relative
//! `PATH` entries too.

use crate::programs;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How the tools of a run are found.
pub(crate) struct Lookup;

/// A tool as it starts: the file found for it, and what it runs with beside its environment.
pub(crate) struct Found {
    pub(crate) program: PathBuf,
    pub(crate) environment: Vec<(String, String)>,
}

impl Lookup {
    /// The file `program` starts as, run with `environment`: one with a directory (or, on Windows, a drive or a
    /// stream) as it is written ([`programs::runs_as_written`]); a bare name found on the `PATH` it runs with
    /// ([`programs::path_of`]), outside relative directories ([`programs::search`]). A batch file (`npm.cmd`) found on
    /// Windows runs as the runner starts one: with `NoDefaultCurrentDirectoryInExePath`, and its `PATH` without relative
    /// directories. A tool whose environment has no `PATH` at all is found on this process's own, by the same rules, as
    /// Rust's own lookup would find it there; an empty `PATH` searches nothing.
    pub(crate) fn find(&self, program: &str, environment: &BTreeMap<String, String>) -> std::io::Result<Found> {
        self.find_with(program, environment, std::env::var_os("PATH").as_deref(), cfg!(windows))
    }

    /// [`Lookup::find`] as `windows` would, or not, with no `PATH` to fall back on.
    #[cfg(test)]
    pub(crate) fn find_on(&self, program: &str, environment: &BTreeMap<String, String>, windows: bool) -> std::io::Result<Found> {
        self.find_with(program, environment, None, windows)
    }

    /// [`Lookup::find`] as `windows` would, or not, falling back on `fallback` when `environment` has no `PATH`.
    pub(crate) fn find_with(
        &self,
        program: &str,
        environment: &BTreeMap<String, String>,
        fallback: Option<&std::ffi::OsStr>,
        windows: bool,
    ) -> std::io::Result<Found> {
        if program.is_empty() || programs::runs_as_written(program, windows) {
            return Ok(Found {
                program: PathBuf::from(program),
                environment: Vec::new(),
            });
        }
        // Only a missing `PATH` falls back; an empty one, as any empty entry, searches nothing.
        let path = programs::path_of(environment, windows)
            .or_else(|| fallback.map(std::ffi::OsStr::to_os_string))
            .unwrap_or_default();
        let found = programs::search(program, &path, windows, Some(&[])).ok_or_else(|| {
            missing(format!(
                "{program} isn't on PATH outside relative directories, which are never searched for a tool: install it on PATH, or name its directory by its absolute path"
            ))
        })?;
        let environment = batch_environment(&found, &path, windows);
        Ok(Found {
            program: found,
            environment,
        })
    }
}

/// What `program` runs with when it is a batch file on `windows` (`.bat`, `.cmd`, in any case): `NoDefaultCurrentDirectoryInExePath`,
/// so `cmd.exe` never searches the directory it runs in for the bare commands it runs, and its `PATH` without relative
/// directories. Nothing for any other program.
fn batch_environment(program: &Path, path: &std::ffi::OsStr, windows: bool) -> Vec<(String, String)> {
    if !(windows && programs::is_batch(&program.to_string_lossy())) {
        return Vec::new();
    }
    let kept = std::env::join_paths(programs::absolute_directories(path))
        .map(|kept| kept.to_string_lossy().into_owned())
        .unwrap_or_default();
    vec![
        ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
        ("PATH".to_owned(), kept),
    ]
}

/// A tool that isn't found, saying why.
fn missing(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::NotFound, message)
}

#[cfg(test)]
#[path = "lookup_tests.rs"]
mod tests;
