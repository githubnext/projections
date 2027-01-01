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
}

/// `program`, to start for `purpose` (a few words: `Git`, `ask Go its version`). A bare name (`open`, `cp`) is found
/// on this process's `PATH` as [`super::which`] finds it, never in the directory the CLI runs in; a path starts as it
/// is, as the runner's programs do, which it has found already.
pub(crate) fn launch(program: impl AsRef<OsStr>, purpose: impl Into<String>) -> Launch {
    let program = program.as_ref();
    let (found, missing) = match program.to_str().filter(|name| super::is_bare(name)) {
        Some(name) => match super::which(name) {
            Some(found) => (found.into_os_string(), None),
            None => (program.to_owned(), Some(format!("{name} isn't on PATH"))),
        },
        None => (program.to_owned(), None),
    };
    #[expect(clippy::disallowed_methods, reason = "the one place the CLI starts a process, which records it")]
    let command = Command::new(found);
    Launch {
        command,
        purpose: purpose.into(),
        missing,
    }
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
        self.command.stdin(stdin);
        self
    }

    pub(crate) fn stdout(&mut self, stdout: impl Into<Stdio>) -> &mut Self {
        self.command.stdout(stdout);
        self
    }

    pub(crate) fn stderr(&mut self, stderr: impl Into<Stdio>) -> &mut Self {
        self.command.stderr(stderr);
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
        let started = self.missing().and_then(|()| self.command.spawn());
        match started {
            Ok(child) => Ok((child, self.record(started::Outcome::Running))),
            Err(error) => {
                self.record(started::Outcome::DidNotStart(error.to_string()));
                Err(error)
            }
        }
    }

    /// Runs it to its end, collecting its output, recorded with how it ended.
    pub(crate) fn output(&mut self) -> io::Result<Output> {
        let output = self.missing().and_then(|()| self.command.output());
        match &output {
            Ok(output) => self.record(started::Outcome::Ended(started::ended(output.status))),
            Err(error) => self.record(started::Outcome::DidNotStart(error.to_string())),
        };
        output
    }

    /// Runs it to its end, recorded with how it ended.
    pub(crate) fn status(&mut self) -> io::Result<ExitStatus> {
        let status = self.missing().and_then(|()| self.command.status());
        match &status {
            Ok(status) => self.record(started::Outcome::Ended(started::ended(*status))),
            Err(error) => self.record(started::Outcome::DidNotStart(error.to_string())),
        };
        status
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
