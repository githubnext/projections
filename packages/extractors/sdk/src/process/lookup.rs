//! Where a tool named without a directory is found ([`Lookup`]): as the runner finds the programs it starts
//! ([`crate::programs`]), by its absolute path, never by the system's own lookup, which searches relative `PATH`
//! entries and, without `--trust`, would search the examined repository's directories on `PATH` too.

use crate::programs;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How the tools of one run are found.
pub(crate) struct Lookup {
    /// Whether the run is trusted (`capabilities.trusted`), when the repository already runs its own code.
    trusted: bool,
    /// The examined repository's directories on disk (its root, checkout and Git directory), which a run without trust
    /// never finds a tool in.
    repository: Vec<PathBuf>,
}

/// A tool as it starts: the file found for it, and what it runs with beside its environment.
pub(crate) struct Found {
    pub(crate) program: PathBuf,
    pub(crate) environment: Vec<(String, String)>,
}

impl Lookup {
    /// The lookup for the run `request` asks for.
    pub(crate) fn of(request: &Value) -> Self {
        let repository = &request["repository"];
        Self {
            trusted: request["capabilities"]["trusted"] == true,
            repository: [&repository["root"], &repository["checkout"], &repository["git"]["directory"]]
                .into_iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect(),
        }
    }

    /// The file `program` starts as, run in `cwd` with `environment`: one with a directory as it is under trust, and
    /// without trust only as the absolute path it names from `cwd`, outside the examined repository, the directory it
    /// runs in and this process's, and the checkout each of those is in ([`programs::named_path`]); a bare name found
    /// on the `PATH` it runs with ([`programs::path_of`]), outside relative directories, and without trust outside the
    /// same directories, and on Windows only as an `.exe`. Under trust, a batch file (`npm.cmd`) found on Windows runs
    /// as the runner starts one:
    /// with `NoDefaultCurrentDirectoryInExePath`, and its `PATH` without relative directories.
    /// A tool whose environment has no `PATH` at all is found on this process's own, by the same rules, as Rust's own
    /// lookup would find it there; an empty `PATH` searches nothing.
    pub(crate) fn find(&self, program: &str, cwd: &Path, environment: &BTreeMap<String, String>) -> std::io::Result<Found> {
        self.find_with(program, cwd, environment, std::env::var_os("PATH").as_deref(), cfg!(windows))
    }

    /// [`Lookup::find`] as `windows` would, or not, with no `PATH` to fall back on.
    #[cfg(test)]
    pub(crate) fn find_on(
        &self,
        program: &str,
        cwd: &Path,
        environment: &BTreeMap<String, String>,
        windows: bool,
    ) -> std::io::Result<Found> {
        self.find_with(program, cwd, environment, None, windows)
    }

    /// [`Lookup::find`] as `windows` would, or not, falling back on `fallback` when `environment` has no `PATH`.
    pub(crate) fn find_with(
        &self,
        program: &str,
        cwd: &Path,
        environment: &BTreeMap<String, String>,
        fallback: Option<&std::ffi::OsStr>,
        windows: bool,
    ) -> std::io::Result<Found> {
        let here = std::env::current_dir().ok();
        self.find_here(program, cwd, environment, fallback, windows, here.as_deref())
    }

    /// [`Lookup::find_with`] for a process running in `here`, which a tool without trust is never started from.
    pub(crate) fn find_here(
        &self,
        program: &str,
        cwd: &Path,
        environment: &BTreeMap<String, String>,
        fallback: Option<&std::ffi::OsStr>,
        windows: bool,
        here: Option<&Path>,
    ) -> std::io::Result<Found> {
        let as_written = || Found {
            program: PathBuf::from(program),
            environment: Vec::new(),
        };
        // A name with a `:` on Windows (a drive, `C:node`; a stream, `node.exe::$DATA`) is left to Rust's own lookup,
        // which searches relative directories too: never without trust.
        if windows && !self.trusted && !programs::has_directory(program) && program.contains(':') {
            return Err(missing(format!(
                "{program} names a drive or a stream, which a tool never runs as without --trust: name the tool's .exe"
            )));
        }
        if program.is_empty() || (self.trusted && (programs::has_directory(program) || (windows && program.contains(':')))) {
            return Ok(as_written());
        }
        // Only a missing `PATH` falls back; an empty one, as any empty entry, searches nothing.
        let path = programs::path_of(environment, windows)
            .or_else(|| fallback.map(std::ffi::OsStr::to_os_string))
            .unwrap_or_default();
        if programs::has_directory(program) {
            // Without trust, a path is started only outside the repository, by the absolute path checked; a batch file's
            // own bare commands are never found there either.
            let excluded = self.excluded(cwd, here);
            let excluded: Vec<&Path> = excluded.iter().map(PathBuf::as_path).collect();
            let found = programs::named_path(program, cwd, &excluded).map_err(|refused| match refused {
                programs::Refused::Inside(reason) => missing(format!("{reason}: name one outside them, or pass --trust")),
                programs::Refused::Unrunnable(reason) => {
                    missing(format!("{reason}: name a program this process may start, outside the repository"))
                }
            })?;
            let environment = batch_environment(&found, &path, &excluded, windows);
            return Ok(Found {
                program: found,
                environment,
            });
        }
        if self.trusted {
            let found = programs::search(program, &path, windows, Some(&[])).ok_or_else(|| {
                missing(format!(
                    "{program} isn't on PATH outside relative directories, which are never searched for a tool: install it on PATH, or name its directory by its absolute path"
                ))
            })?;
            let environment = batch_environment(&found, &path, &[], windows);
            return Ok(Found {
                program: found,
                environment,
            });
        }
        let excluded = self.excluded(cwd, here);
        let excluded: Vec<&Path> = excluded.iter().map(PathBuf::as_path).collect();
        let refused = || {
            missing(format!(
                "{program} isn't on PATH outside the examined repository, the directory it runs in and relative directories, which a tool never runs from without --trust: install it elsewhere on PATH"
            ))
        };
        let name = untrusted_name(program, windows).ok_or_else(refused)?;
        let program = programs::search(&name, &path, windows, Some(&excluded)).ok_or_else(refused)?;
        Ok(Found {
            program,
            environment: Vec::new(),
        })
    }

    /// The directories a tool run in `cwd` by a process running in `here` is never started from without trust: the
    /// examined repository's, `cwd`, `here` whether or not it is in a checkout, and the checkout each of those is in
    /// ([`programs::excluded_from`]).
    fn excluded(&self, cwd: &Path, here: Option<&Path>) -> Vec<PathBuf> {
        let places: Vec<&Path> = self.repository.iter().map(PathBuf::as_path).chain([cwd]).collect();
        programs::excluded_from(&places, here)
    }
}

/// The file name a tool named `program`, without a directory, is found as without trust: on `windows` only the `.exe` it
/// is installed as (a bare name with `.exe`, or one already ending in it), since another kind of file (`.com`, a batch
/// file whose own commands aren't checked) never runs; elsewhere the name as it is. `None` for any other on `windows`.
fn untrusted_name(program: &str, windows: bool) -> Option<String> {
    if !windows {
        Some(program.to_owned())
    } else if programs::is_bare(program) {
        Some(format!("{program}.exe"))
    } else if program.to_ascii_lowercase().ends_with(".exe") {
        Some(program.to_owned())
    } else {
        None
    }
}

/// What `program` runs with when it is a batch file on `windows` (`.bat`, `.cmd`, in any case): `NoDefaultCurrentDirectoryInExePath`,
/// so `cmd.exe` never searches the directory it runs in for the bare commands it runs, and its `PATH` without relative
/// directories or one in `excluded`, so it never finds them in the repository either. Nothing for any other program.
fn batch_environment(program: &Path, path: &std::ffi::OsStr, excluded: &[&Path], windows: bool) -> Vec<(String, String)> {
    if !(windows && programs::is_batch(&program.to_string_lossy())) {
        return Vec::new();
    }
    let kept = std::env::join_paths(programs::kept_directories(path, excluded, windows))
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
