//! The CLI starts its programs through one recorded place, so a run lists what the CLI started. That place is
//! [`launch`]: its own Git, an extractor, a tool the runner runs, a probe doctor makes, a renderer build, the browser it
//! drives or opens. Each start is recorded ([`super::started`]). The list is an audit trail of the CLI's own code, not a
//! guarantee: what those programs start in turn is invisible to it.

use std::{
    ffi::OsStr,
    io,
    path::Path,
    process::{Child, Command, ExitStatus, Output, Stdio},
};

use super::started::{self, Start};

/// A program about to start, for a purpose: configured as a [`Command`] is, and started only by [`Launch::spawn`],
/// [`Launch::output`] or [`Launch::status`], which record the start and, when they see it, how it ended.
pub(crate) struct Launch {
    command: Command,
    purpose: String,
    /// Why a bare name wasn't found on `PATH`, which starting it says.
    missing: Option<String>,
    /// The standard streams asked for, applied when it starts: each way of starting it has its own defaults, as
    /// [`Command`]'s own do.
    streams: Streams,
}

/// Standard input, output and error, each as asked for, or `None` for the way of starting it to choose.
#[derive(Default)]
struct Streams {
    stdin: Option<Stdio>,
    stdout: Option<Stdio>,
    stderr: Option<Stdio>,
}

/// What a standard stream is when nothing asked for one: [`Launch::spawn`] and [`Launch::status`] inherit all three,
/// and [`Launch::output`] reads nothing from stdin and collects the other two, as [`Command`] does.
type Defaults = [fn() -> Stdio; 3];

/// [`Launch::spawn`]'s and [`Launch::status`]'s defaults.
const INHERITED: Defaults = [Stdio::inherit, Stdio::inherit, Stdio::inherit];

/// [`Launch::output`]'s defaults.
const COLLECTED: Defaults = [Stdio::null, Stdio::piped, Stdio::piped];

/// `program`, to start for `purpose` (a few words: `Git`, `ask Go its version`). A bare name (`open`, `cp`) is found
/// on this process's `PATH` ([`found_on`]), and the absolute file found is what starts and what is recorded; a path
/// starts as it is, as the runner's programs do, which it has found already.
pub(crate) fn launch(program: impl AsRef<OsStr>, purpose: impl Into<String>) -> Launch {
    let program = program.as_ref();
    let (found, missing) = match program.to_str().filter(|name| super::is_bare(name)) {
        Some(name) => match found_on(name, std::env::var_os("PATH").as_deref(), cfg!(windows)) {
            Ok(found) => (found.into_os_string(), None),
            Err(missing) => (program.to_owned(), Some(missing)),
        },
        None => (program.to_owned(), None),
    };
    #[expect(clippy::disallowed_methods, reason = "the one place the CLI starts a process, which records it")]
    let command = Command::new(found);
    Launch {
        command,
        purpose: purpose.into(),
        missing,
        streams: Streams::default(),
    }
}

/// How a process waited for within a limit went ([`wait_within`]).
#[derive(Debug)]
pub(crate) enum Waited {
    /// It ended by itself.
    Ended(ExitStatus),
    /// It ran past the limit, and was stopped for it.
    TimedOut,
    /// Whether it ended couldn't be read; it was stopped.
    Failed,
}

/// Whether a run that `began` is stopped for its deadline now: `limit` has passed, and it hasn't `failed` already or been
/// `stopped` for another reason, which its record would then say instead.
pub(super) fn due(failed: bool, stopped: bool, began: std::time::Instant, limit: std::time::Duration) -> bool {
    !failed && !stopped && began.elapsed() > limit
}

/// Waits for `child`, started as `recorded`, for at most `limit`, looking every `poll`: past it, it is stopped, and its
/// record says it timed out and was stopped. Every probe that stops a program for a deadline waits through here.
pub(crate) fn wait_within(child: &mut Child, recorded: &Start, limit: std::time::Duration, poll: std::time::Duration) -> Waited {
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                recorded.ended(status);
                return Waited::Ended(status);
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(poll),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                recorded.timed_out();
                return Waited::TimedOut;
            }
            Err(_) => {
                let _ = child.kill();
                if let Ok(status) = child.wait() {
                    recorded.ended(status);
                }
                return Waited::Failed;
            }
        }
    }
}

/// The absolute file the bare `name` is on the search path `path`, as `windows` would find it, looking only in its
/// absolute directories: the chokepoint starts exactly the absolute program it found and recorded. Why not, when it
/// isn't there.
fn found_on(name: &str, path: Option<&OsStr>, windows: bool) -> Result<std::path::PathBuf, String> {
    path.and_then(|path| super::program::search(name, path, windows, Some(&[])))
        .filter(|found| found.is_absolute())
        .ok_or_else(|| format!("{name} isn't in an absolute directory on PATH"))
}

impl Launch {
    pub(crate) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.command.arg(arg);
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.command.args(args);
        self
    }

    pub(crate) fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.command.env(key, value);
        self
    }

    pub(crate) fn envs<I, K, V>(&mut self, variables: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.command.envs(variables);
        self
    }

    pub(crate) fn env_clear(&mut self) -> &mut Self {
        self.command.env_clear();
        self
    }

    pub(crate) fn current_dir(&mut self, directory: impl AsRef<Path>) -> &mut Self {
        self.command.current_dir(directory);
        self
    }

    pub(crate) fn stdin(&mut self, stdin: impl Into<Stdio>) -> &mut Self {
        self.streams.stdin = Some(stdin.into());
        self
    }

    pub(crate) fn stdout(&mut self, stdout: impl Into<Stdio>) -> &mut Self {
        self.streams.stdout = Some(stdout.into());
        self
    }

    pub(crate) fn stderr(&mut self, stderr: impl Into<Stdio>) -> &mut Self {
        self.streams.stderr = Some(stderr.into());
        self
    }

    /// The program it starts, as found.
    pub(crate) fn get_program(&self) -> &OsStr {
        self.command.get_program()
    }

    /// The [`Command`] itself, for what only it takes (a process group, a hook before it runs, a Windows job's flags).
    /// Start it with [`Launch::spawn`], [`Launch::output`] or [`Launch::status`], never through this.
    pub(crate) fn command(&mut self) -> &mut Command {
        &mut self.command
    }

    /// Starts it, recorded as started: say how it ended with the [`Start`] returned.
    pub(crate) fn spawn(&mut self) -> io::Result<(Child, Start)> {
        self.start(INHERITED)
    }

    /// Runs it to its end, collecting its output: recorded as started once it has, then with how it ended.
    pub(crate) fn output(&mut self) -> io::Result<Output> {
        let (child, recorded) = self.start(COLLECTED)?;
        let output = child.wait_with_output()?;
        recorded.ended(output.status);
        Ok(output)
    }

    /// Runs it to its end: recorded as started once it has, then with how it ended.
    pub(crate) fn status(&mut self) -> io::Result<ExitStatus> {
        let (mut child, recorded) = self.start(INHERITED)?;
        let status = child.wait()?;
        recorded.ended(status);
        Ok(status)
    }

    /// Starts it with the standard streams asked for, else `defaults`, and records the start, or why it didn't.
    fn start(&mut self, defaults: Defaults) -> io::Result<(Child, Start)> {
        let [stdin, stdout, stderr] = defaults;
        let streams = std::mem::take(&mut self.streams);
        self.command
            .stdin(streams.stdin.unwrap_or_else(stdin))
            .stdout(streams.stdout.unwrap_or_else(stdout))
            .stderr(streams.stderr.unwrap_or_else(stderr));
        let started = self.missing().and_then(|()| self.command.spawn());
        match started {
            Ok(child) => Ok((child, self.record(started::Outcome::Running))),
            Err(error) => {
                self.record(started::Outcome::DidNotStart(error.to_string()));
                Err(error)
            }
        }
    }

    /// Fails as a missing program does when a bare name wasn't found on `PATH`.
    fn missing(&self) -> io::Result<()> {
        match &self.missing {
            Some(reason) => Err(io::Error::new(io::ErrorKind::NotFound, reason.clone())),
            None => Ok(()),
        }
    }

    fn record(&self, outcome: started::Outcome) -> Start {
        let directory = match self.command.get_current_dir() {
            Some(directory) if directory.is_absolute() => Some(directory.to_path_buf()),
            Some(directory) => std::env::current_dir().ok().map(|current| current.join(directory)),
            None => std::env::current_dir().ok(),
        };
        started::record(self.command.get_program(), &self.purpose, directory, outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::found_on;

    /// A search path of `directories`.
    fn path(directories: &[std::path::PathBuf]) -> std::ffi::OsString {
        std::env::join_paths(directories).unwrap()
    }

    // Only a file in an absolute directory of PATH is found, and it is found by its absolute path; an empty or relative
    // entry is never searched.
    #[cfg(unix)]
    #[test]
    fn a_bare_name_is_found_only_in_an_absolute_directory_of_path() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let tool = directory.path().join("projections-launch-tool");
        std::fs::write(&tool, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        // The same directory named relative to where the test runs.
        let current = std::env::current_dir().unwrap();
        let relative = current
            .components()
            .skip(1)
            .map(|_| std::path::PathBuf::from(".."))
            .chain([directory.path().strip_prefix("/").unwrap().to_path_buf()])
            .collect::<std::path::PathBuf>();
        assert!(relative.is_relative() && relative.join("projections-launch-tool").is_file());
        let name = "projections-launch-tool";
        for skipped in [path(std::slice::from_ref(&relative)), path(&[std::path::PathBuf::new(), relative])] {
            assert_eq!(
                found_on(name, Some(&skipped), false),
                Err(format!("{name} isn't in an absolute directory on PATH")),
                "{skipped:?}"
            );
        }
        assert_eq!(found_on(name, Some(&path(&[directory.path().to_path_buf()])), false), Ok(tool));
        assert!(found_on(name, None, false).is_err());
    }
}
