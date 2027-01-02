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
        Arc, Mutex, OnceLock,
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
static STARTS: History = History::new(MOST_KEPT_STARTS);

/// The latest starts, oldest first, at most so many.
struct History {
    entries: Mutex<VecDeque<Entry>>,
    limit: usize,
}

impl History {
    const fn new(limit: usize) -> Self {
        Self {
            entries: Mutex::new(VecDeque::new()),
            limit,
        }
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, VecDeque<Entry>> {
        self.entries.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Keeps a new start, made by `started` with the next number, with its `outcome`, and says it, letting go of the
    /// oldest past the limit. The number is taken under the history's lock, so the history stays in number order.
    fn push(&self, started: impl FnOnce(u64) -> Started, outcome: Outcome) -> Arc<Started> {
        let mut entries = self.entries();
        let started = Arc::new(started(NEXT.fetch_add(1, Ordering::SeqCst)));
        say(&started.line(&outcome));
        entries.push_back(Entry {
            started: started.clone(),
            outcome,
        });
        while entries.len() > self.limit {
            entries.pop_front();
        }
        started
    }

    /// Sets how `started` went, while this history still holds it.
    fn settle(&self, started: &Started, outcome: Outcome) {
        if let Some(entry) = self.entries().iter_mut().find(|entry| entry.started.number == started.number) {
            entry.outcome = outcome;
        }
    }

    /// Its starts, oldest first, one line each.
    fn lines(&self) -> Vec<String> {
        self.entries().iter().map(|entry| entry.started.line(&entry.outcome)).collect()
    }
}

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

/// What a start was, which its record and its [`Start`] share: whatever the history has let go of, its end can still
/// be said.
#[derive(Debug)]
struct Started {
    number: u64,
    program: String,
    purpose: String,
    directory: Option<PathBuf>,
}

impl Started {
    /// One line that says it with `outcome`: `process 3: /usr/bin/git (Git) in .: exited with 0`.
    fn line(&self, outcome: &Outcome) -> String {
        let outcome = match outcome {
            Outcome::Running => "started".to_owned(),
            Outcome::Ended(ended) => ended.clone(),
            Outcome::TimedOut => "timed out and was stopped".to_owned(),
            Outcome::DidNotStart(reason) => format!("didn't start: {reason}"),
        };
        let directory = self.directory.as_deref().map_or_else(
            || "an unknown directory".to_owned(),
            |directory| shown(directory, REPOSITORY.get().map(PathBuf::as_path)),
        );
        // Each is shown as a terminal would show it, never acted on: a program or directory named with a newline or an
        // escape sequence can't write a line of its own or restyle the ones around it ([`crate::render::printable`]).
        let shown = crate::render::printable;
        format!(
            "process {}: {} ({}) in {}: {}",
            self.number,
            shown(&self.program),
            shown(&self.purpose),
            shown(&directory),
            shown(&outcome)
        )
    }
}

/// A start in the history, with how it went as far as it is known.
#[derive(Debug)]
struct Entry {
    started: Arc<Started>,
    outcome: Outcome,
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

/// A start the code that made it may say the end of. It keeps what it was, so its end is said under `--verbose`
/// however many starts came after it; only the history they're listed in is bounded.
#[derive(Clone)]
pub(crate) struct Start(Arc<Started>, &'static History);

impl Start {
    /// It ended with `status`.
    pub(crate) fn ended(&self, status: ExitStatus) {
        update(self, Outcome::Ended(ended(status)));
    }

    /// It ran past its time and was stopped.
    pub(crate) fn timed_out(&self) {
        update(self, Outcome::TimedOut);
    }

    /// It ended with `status`, stopped for running past its time when `timed_out`.
    pub(crate) fn settled(&self, status: ExitStatus, timed_out: bool) {
        if timed_out {
            self.timed_out();
        } else {
            self.ended(status);
        }
    }
}

/// Records a start of `program` for `purpose` in `directory`, and says it under `--verbose`.
pub(super) fn record(program: &OsStr, purpose: &str, directory: Option<PathBuf>, outcome: Outcome) -> Start {
    record_in(&STARTS, program, purpose, directory, outcome)
}

/// [`record`] in `history`.
fn record_in(history: &'static History, program: &OsStr, purpose: &str, directory: Option<PathBuf>, outcome: Outcome) -> Start {
    let started = history.push(
        |number| Started {
            number,
            program: program.to_string_lossy().into_owned(),
            purpose: purpose.to_owned(),
            directory,
        },
        outcome,
    );
    Start(started, history)
}

/// Says how `start` went under `--verbose`, whether or not its history still holds it, and records it there if it
/// does. Returns the line it says.
fn update(start: &Start, outcome: Outcome) -> String {
    let Start(started, history) = start;
    let line = started.line(&outcome);
    say(&line);
    history.settle(started, outcome);
    line
}

fn say(line: &str) {
    if verbose() {
        eprintln!("projections: {line}");
    }
}

/// The starts this process has recorded, oldest first, one line each, as `--verbose` says them.
pub(crate) fn listed() -> Vec<String> {
    STARTS.lines()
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

    /// The line the history holds for the start whose purpose is `purpose`, if it holds one.
    fn line_for(purpose: &str) -> Option<String> {
        listed().into_iter().find(|line| line.contains(&format!("({purpose})")))
    }

    // A program run to its end is recorded as started while it runs, not only once it ends: a probe that hangs, a
    // clone or `taskkill` shows up at once.
    #[cfg(unix)]
    #[test]
    fn a_program_run_to_its_end_is_recorded_as_started_while_it_runs() {
        let directory = tempfile::tempdir().unwrap();
        let release = directory.path().join("release");
        let waits = format!("while [ ! -e '{}' ]; do sleep 0.02; done; echo done", release.display());
        let (status, output) = ("test a running status", "test a running output");
        let running = [status, output].map(|purpose| {
            let waits = waits.clone();
            std::thread::spawn(move || {
                let mut launch = super::super::launch("sh", purpose);
                launch.args(["-c", &waits]);
                match purpose {
                    "test a running status" => launch
                        .stdout(std::process::Stdio::null())
                        .status()
                        .map(|status| (status, Vec::new())),
                    _ => launch.output().map(|output| (output.status, output.stdout)),
                }
            })
        });
        for purpose in [status, output] {
            let mut line = None;
            for _ in 0..500 {
                line = line_for(purpose);
                if line.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let line = line.expect("recorded while it runs");
            assert!(line.ends_with(": started"), "{line}");
        }
        std::fs::write(&release, "").unwrap();
        let [by_status, by_output] = running.map(|thread| thread.join().unwrap().unwrap());
        assert!(by_status.0.success() && by_status.1.is_empty());
        // `output` collects stdout, as `Command::output` does.
        assert_eq!((by_output.0.success(), by_output.1.as_slice()), (true, &b"done\n"[..]));
        for purpose in [status, output] {
            assert!(line_for(purpose).unwrap().ends_with(": exited with 0"));
        }
    }

    // A program or directory named with a newline or an escape sequence is shown escaped, on its one line.
    #[test]
    fn a_start_is_said_on_one_line_whatever_its_names_hold() {
        static HISTORY: History = History::new(2);
        let start = record_in(
            &HISTORY,
            OsStr::new("/bin/tool\nprocess 9: forged\u{1b}[2J"),
            "probe\u{202e}",
            Some(PathBuf::from("/tmp/a\rb")),
            Outcome::Running,
        );
        let line = update(&start, Outcome::DidNotStart("no such file\n".into()));
        assert!(!line.contains(['\n', '\r', '\u{1b}', '\u{202e}']), "{line}");
        assert!(
            line.ends_with(r"/bin/tool\nprocess 9: forged\x1b[2J (probe\u{202e}) in /tmp/a\rb: didn't start: no such file\n"),
            "{line}"
        );
    }

    // A long-lived program's end is said however many starts came after it, past the history's bound.
    #[test]
    fn a_start_the_history_let_go_of_still_says_its_end() {
        static HISTORY: History = History::new(2);
        let early = record_in(&HISTORY, OsStr::new("/bin/browser"), "browser", None, Outcome::Running);
        for _ in 0..2 {
            record_in(
                &HISTORY,
                OsStr::new("/bin/git"),
                "Git",
                None,
                Outcome::Ended("exited with 0".into()),
            );
        }
        assert!(
            HISTORY.lines().iter().all(|line| line.contains("(Git)")),
            "the history let go of it"
        );
        assert_eq!(
            update(&early, Outcome::TimedOut),
            format!(
                "process {}: /bin/browser (browser) in an unknown directory: timed out and was stopped",
                early.0.number
            )
        );
    }

    // Starts recorded at once from many threads are kept in number order, and the history lets go of the lowest.
    #[test]
    fn concurrent_starts_are_kept_oldest_first_and_the_oldest_are_let_go_of() {
        static HISTORY: History = History::new(50);
        let threads: Vec<_> = (0..16)
            .map(|_| {
                std::thread::spawn(|| {
                    (0..20)
                        .map(|_| record_in(&HISTORY, OsStr::new("/bin/git"), "Git", None, Outcome::Running).0.number)
                        .collect::<Vec<u64>>()
                })
            })
            .collect();
        let mut numbers: Vec<u64> = threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect();
        numbers.sort_unstable();
        let kept: Vec<u64> = HISTORY.entries().iter().map(|entry| entry.started.number).collect();
        assert_eq!(kept, numbers[numbers.len() - 50..], "kept in number order, the highest");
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
        assert!(
            line.contains("didn't start: projections-no-such-program isn't in an absolute directory on PATH"),
            "{line}"
        );
    }
}
