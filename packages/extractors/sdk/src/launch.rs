//! The Rust SDK and the Rust built-ins start programs through one recorded place, so a run lists what that code
//! started. That place is [`launch`]: the tool runner behind [`crate::Context::tool`], the SDK's own Git, and a
//! program an extractor speaks to while it runs (an MCP server) all start through it. Each start is recorded
//! ([`started`]), and when the runner asks ([`REPORT_STARTED`]) the extractor reports the record beside its extraction
//! or failure report as `started`, which the runner adds to its own (`--verbose`, and a failed extraction's log). The
//! record is an audit trail of that code, not a guarantee: what those programs start in turn, and what third-party
//! libraries start internally, is invisible to it.
//!
//! Run a tool with [`crate::Context::tool`]: it checks trust, gives the tool its environment and bounds its output.
//! Use [`launch`] itself only for what that can't run, such as a program the extractor speaks to while it runs.

use std::{
    ffi::OsStr,
    io,
    path::Path,
    process::{Child, Command, ExitStatus, Output, Stdio},
};

mod started;

pub use started::{MAX_STARTED, Outcome, REPORT_STARTED, Start, Started, adopt_reported, read_started, reporting, started, take_started};
pub(crate) use started::{adopt, not_started};

/// A program about to start, for a purpose: configured as a [`Command`] is, and started only by [`Launch::spawn`],
/// [`Launch::output`] or [`Launch::status`], which record the start and, when they see it, how it ended.
pub struct Launch {
    command: Command,
    purpose: Option<String>,
}

/// `program`, to start for `purpose` (a few words, as [`crate::ToolCommand::purpose`] takes them; `None` for none),
/// started as [`Command::new`] starts it: find the program first where it must be found some way of your own.
pub fn launch(program: impl AsRef<OsStr>, purpose: Option<&str>) -> Launch {
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place the Rust SDK starts a process, which records it"
    )]
    let command = Command::new(program);
    Launch {
        command,
        purpose: purpose.map(str::to_owned),
    }
}

impl Launch {
    pub fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.command.arg(arg);
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.command.args(args);
        self
    }

    pub fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.command.env(key, value);
        self
    }

    pub fn envs<I, K, V>(&mut self, variables: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.command.envs(variables);
        self
    }

    pub fn env_clear(&mut self) -> &mut Self {
        self.command.env_clear();
        self
    }

    pub fn current_dir(&mut self, directory: impl AsRef<Path>) -> &mut Self {
        self.command.current_dir(directory);
        self
    }

    pub fn stdin(&mut self, stdin: impl Into<Stdio>) -> &mut Self {
        self.command.stdin(stdin);
        self
    }

    pub fn stdout(&mut self, stdout: impl Into<Stdio>) -> &mut Self {
        self.command.stdout(stdout);
        self
    }

    pub fn stderr(&mut self, stderr: impl Into<Stdio>) -> &mut Self {
        self.command.stderr(stderr);
        self
    }

    /// The program it starts.
    pub fn get_program(&self) -> &OsStr {
        self.command.get_program()
    }

    /// The [`Command`] itself, for what only it takes (a process group, a hook before it runs). Start it with
    /// [`Launch::spawn`], [`Launch::output`] or [`Launch::status`], never through this.
    pub fn command(&mut self) -> &mut Command {
        &mut self.command
    }

    /// Starts it, recorded as started: say how it ended with the [`Start`] returned.
    pub fn spawn(&mut self) -> io::Result<(Child, Start)> {
        match self.command.spawn() {
            Ok(child) => Ok((child, self.record(Outcome::Running))),
            Err(error) => {
                self.record(Outcome::NotStarted(error.to_string()));
                Err(error)
            }
        }
    }

    /// Runs it to its end, collecting its output, recorded with how it ended.
    pub fn output(&mut self) -> io::Result<Output> {
        let output = self.command.output();
        match &output {
            Ok(output) => self.record(Outcome::of(output.status)),
            Err(error) => self.record(Outcome::NotStarted(error.to_string())),
        };
        output
    }

    /// Runs it to its end, recorded with how it ended.
    pub fn status(&mut self) -> io::Result<ExitStatus> {
        let status = self.command.status();
        match &status {
            Ok(status) => self.record(Outcome::of(*status)),
            Err(error) => self.record(Outcome::NotStarted(error.to_string())),
        };
        status
    }

    fn record(&self, outcome: Outcome) -> Start {
        started::record(
            self.command.get_program(),
            self.purpose.as_deref(),
            self.command.get_current_dir(),
            outcome,
        )
    }
}

#[cfg(test)]
mod tests;
