//! The record of the programs the CLI started in this run ([`super::launch`]): what it found for each, why it started
//! it, the directory it ran in and how it ended. `--verbose` says each on stderr as it happens, and a failed
//! extraction's log keeps the record ([`listed`]). It is an audit trail of the CLI's own code, not a guarantee: what
//! those programs start in turn is invisible to it.

use std::{
    collections::VecDeque,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::ExitStatus,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use super::super::constants::MOST_KEPT_STARTS;

/// The variable that says each start on stderr, as `--verbose` does, when it is set to anything but empty, `0`,
/// `false`, `no` or `off`.
pub const VERBOSE_VARIABLE: &str = "PROJECTIONS_VERBOSE";

/// Whether `--verbose` was passed to this process.
static VERBOSE: AtomicBool = AtomicBool::new(false);

/// The repository this run examines, which a start's directory is shown relative to when it is in it.
static REPOSITORY: OnceLock<PathBuf> = OnceLock::new();

/// The number the next start gets, from 1.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The latest [`MOST_KEPT_STARTS`] starts, oldest first.
static STARTS: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

/// Says each start on stderr for the rest of this process: `--verbose`.
pub fn set_verbose(verbose: bool) {
    VERBOSE.store(verbose, Ordering::SeqCst);
}

/// Whether this process says each start: `--verbose`, or [`VERBOSE_VARIABLE`].
fn verbose() -> bool {
    VERBOSE.load(Ordering::SeqCst) || std::env::var(VERBOSE_VARIABLE).is_ok_and(|value| crate::network::truthy(&value))
}

/// Shows the directory of each later start relative to `repository` when it is in it. Only the first call counts.
pub fn set_repository(repository: &Path) {
    let _ = REPOSITORY.set(repository.to_path_buf());
}

/// How a start went, as far as the code that started it saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Started, and not seen to end: still running, left running, or ended unobserved.
    Running,
    /// Ended, as [`ended`] says it.
    Ended(String),
    /// Ran past its time and was stopped.
    TimedOut,
    /// Stopped by the code that started it.
    Stopped,
    /// Couldn't start, and why.
    DidNotStart(String),
}

/// How a process that ended says it: its exit code, or what ended it.
pub(crate) fn ended(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exited with {code}"),
        None => format!("ended: {status}"),
    }
}

#[derive(Clone, Debug)]
struct Entry {
    number: u64,
    program: String,
    purpose: String,
    directory: Option<PathBuf>,
    outcome: Outcome,
}

impl Entry {
    /// One line that says it: `process 3: /usr/bin/git (Git) in .: exited with 0`.
    fn line(&self) -> String {
        let outcome = match &self.outcome {
            Outcome::Running => "started".to_owned(),
            Outcome::Ended(ended) => ended.clone(),
            Outcome::TimedOut => "timed out and was stopped".to_owned(),
            Outcome::Stopped => "was stopped".to_owned(),
            Outcome::DidNotStart(reason) => format!("didn't start: {reason}"),
        };
        let directory = self.directory.as_deref().map_or_else(
            || "an unknown directory".to_owned(),
            |directory| shown(directory, REPOSITORY.get().map(PathBuf::as_path)),
        );
        format!(
            "process {}: {} ({}) in {directory}: {outcome}",
            self.number, self.program, self.purpose
        )
    }
}

/// `directory` as a start's record shows it: relative to `repository` when it is in it (`.` for its root), else whole.
fn shown(directory: &Path, repository: Option<&Path>) -> String {
    let Some(repository) = repository else {
        return directory.display().to_string();
    };
    let within = directory.strip_prefix(repository).ok().map(Path::to_path_buf).or_else(|| {
        let (directory, repository) = (std::fs::canonicalize(directory).ok()?, std::fs::canonicalize(repository).ok()?);
        directory.strip_prefix(repository).ok().map(Path::to_path_buf)
    });
    match within {
        Some(relative) if relative.as_os_str().is_empty() => ".".to_owned(),
        Some(relative) => relative.display().to_string(),
        None => directory.display().to_string(),
    }
}

/// A start the code that made it may say the end of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Start(u64);

impl Start {
    /// It ended with `status`.
    pub(crate) fn ended(self, status: ExitStatus) {
        update(self.0, Outcome::Ended(ended(status)));
    }

    /// It ran past its time and was stopped.
    pub(crate) fn timed_out(self) {
        update(self.0, Outcome::TimedOut);
    }

    /// It ended with `status`, stopped for running past its time when `timed_out`.
    pub(crate) fn settled(self, status: ExitStatus, timed_out: bool) {
        if timed_out {
            self.timed_out();
        } else {
            self.ended(status);
        }
    }
}

/// Records a start of `program` for `purpose` in `directory`, and says it under `--verbose`.
pub(super) fn record(program: &OsStr, purpose: &str, directory: Option<PathBuf>, outcome: Outcome) -> Start {
    let entry = Entry {
        number: NEXT.fetch_add(1, Ordering::SeqCst),
        program: program.to_string_lossy().into_owned(),
        purpose: purpose.to_owned(),
        directory,
        outcome,
    };
    let number = entry.number;
    say(&entry);
    let mut starts = STARTS.lock().unwrap_or_else(|error| error.into_inner());
    starts.push_back(entry);
    while starts.len() > MOST_KEPT_STARTS {
        starts.pop_front();
    }
    Start(number)
}

/// Records the programs an extractor reported it started (`started`, beside its extraction or failure report), each
/// attributed to it: `by` is its own start's purpose (`extractor of api`). What an extractor reports is its own
/// account, read as it says it.
pub(crate) fn reported(by: &str, starts: &[projections_extractor_sdk::launch::Started]) {
    use projections_extractor_sdk::launch::Outcome as Reported;
    for start in starts {
        let purpose = match &start.purpose {
            Some(purpose) => format!("{purpose}, by the {by}"),
            None => format!("by the {by}"),
        };
        let outcome = match &start.outcome {
            Reported::Running => Outcome::Running,
            Reported::Exited(code) => Outcome::Ended(format!("exited with {code}")),
            Reported::Ended(how) => Outcome::Ended(format!("ended: {how}")),
            Reported::Stopped => Outcome::Stopped,
            Reported::NotStarted(reason) => Outcome::DidNotStart(reason.clone()),
        };
        record(
            OsStr::new(&start.program),
            &purpose,
            start.directory.as_deref().map(PathBuf::from),
            outcome,
        );
    }
}

/// Records how start `number` went, and says it under `--verbose`.
fn update(number: u64, outcome: Outcome) {
    let mut starts = STARTS.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(entry) = starts.iter_mut().find(|entry| entry.number == number) {
        entry.outcome = outcome;
        say(entry);
    }
}

fn say(entry: &Entry) {
    if verbose() {
        eprintln!("projections: {}", entry.line());
    }
}

/// The starts this process has recorded, oldest first, one line each, as `--verbose` says them.
pub(crate) fn listed() -> Vec<String> {
    STARTS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .map(Entry::line)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_in_the_repository_is_shown_relative_to_it() {
        let repository = Path::new("/work/repository");
        assert_eq!(shown(repository, Some(repository)), ".");
        let within = Path::new("packages").join("api");
        assert_eq!(shown(&repository.join(&within), Some(repository)), within.display().to_string());
        assert_eq!(shown(Path::new("/tmp/away"), Some(repository)), "/tmp/away");
        assert_eq!(shown(Path::new("/tmp/away"), None), "/tmp/away");
    }

    #[cfg(unix)]
    #[test]
    fn a_start_is_recorded_with_its_program_purpose_and_end() {
        let directory = tempfile::tempdir().unwrap();
        let mut launch = super::super::launch("true", "test a recorded start");
        launch.current_dir(directory.path());
        let (mut child, start) = launch.spawn().unwrap();
        start.ended(child.wait().unwrap());
        let line = listed()
            .into_iter()
            .find(|line| line.contains("(test a recorded start)"))
            .expect("the start is recorded");
        let found = super::super::which("true").unwrap();
        assert!(line.contains(&format!(": {} (", found.display())), "the program as found: {line}");
        assert!(line.ends_with(": exited with 0"), "{line}");
        assert!(line.contains(&format!(" in {}: ", directory.path().display())), "{line}");
    }

    #[test]
    fn an_extractors_starts_are_recorded_as_its_own() {
        use projections_extractor_sdk::launch::{Outcome as Reported, Started};
        let directory = std::env::temp_dir();
        reported(
            "extractor of reported-starts",
            &[
                Started {
                    program: "/usr/bin/git".into(),
                    purpose: Some("Reading the revision with Git".into()),
                    directory: directory.to_str().map(str::to_owned),
                    outcome: Reported::Exited(0),
                },
                Started {
                    program: "npm".into(),
                    purpose: None,
                    directory: None,
                    outcome: Reported::NotStarted("No such file or directory".into()),
                },
            ],
        );
        let lines: Vec<String> = listed()
            .into_iter()
            .filter(|line| line.contains("by the extractor of reported-starts)"))
            .collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].contains(": /usr/bin/git (Reading the revision with Git, by the extractor of reported-starts) in ")
                && lines[0].ends_with(": exited with 0"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1]
                .contains(": npm (by the extractor of reported-starts) in an unknown directory: didn't start: No such file or directory"),
            "{}",
            lines[1]
        );
    }

    #[test]
    fn a_program_that_isnt_on_path_is_recorded_as_not_started() {
        let error = super::super::launch("projections-no-such-program", "test a missing program")
            .status()
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        let line = listed()
            .into_iter()
            .find(|line| line.contains("(test a missing program)"))
            .expect("the failed start is recorded");
        assert!(line.contains("didn't start: projections-no-such-program isn't on PATH"), "{line}");
    }
}
