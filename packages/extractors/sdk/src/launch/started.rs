//! The record of the programs this extractor process started through [`super::launch`]: each program as started, why,
//! the directory it ran in and how it ended, which the extractor reports as `started` when the runner asks
//! ([`REPORT_STARTED`], docs/contracts/extractor-started.md). It is an audit trail of that
//! code, not a guarantee: what those programs start in turn is invisible to it.

use serde_json::{Map, Value, json};
use std::{
    collections::VecDeque,
    ffi::OsStr,
    path::Path,
    process::ExitStatus,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without it,
/// an extractor reports nothing, as a runner that doesn't read the name would reject it.
pub const REPORT_STARTED: &str = "PROJECTIONS_REPORT_STARTED";

/// The most starts one extraction reports: the latest, as a run's log keeps the latest.
pub const MAX_STARTED: usize = 100;

/// The most characters of a start's program, purpose, directory or reason reported, so a failure report stays small.
const MAX_FIELD_CHARS: usize = 512;

/// The number the next start gets, from 1.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The latest [`MAX_STARTED`] starts, oldest first, each with its number.
static STARTS: Mutex<VecDeque<(u64, Started)>> = Mutex::new(VecDeque::new());

/// How a start went, as far as the code that started it saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Started, and not seen to end.
    Running,
    /// Exited with this code.
    Exited(i32),
    /// Ended without an exit code, as this says (a signal ended it).
    Ended(String),
    /// Stopped by the code that started it (it wrote too much, or didn't exit when asked).
    Stopped,
    /// Couldn't start, and why.
    NotStarted(String),
}

impl Outcome {
    /// How a process that ended with `status` ended.
    pub fn of(status: ExitStatus) -> Self {
        match status.code() {
            Some(code) => Outcome::Exited(code),
            None => Outcome::Ended(status.to_string()),
        }
    }
}

/// One program started, as the protocol's `started` carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// The program as started: the file found for it, or the name when the system found it.
    pub program: String,
    /// Why it started, in the words of the code that started it.
    pub purpose: Option<String>,
    /// The directory it ran in, absolute where known.
    pub directory: Option<String>,
    pub outcome: Outcome,
}

impl Started {
    /// Its JSON: `{"program", "purpose"?, "directory"?, "outcome", "exitCode"?, "reason"?}`.
    pub fn json(&self) -> Value {
        let mut value = json!({"program": self.program});
        if let Some(purpose) = &self.purpose {
            value["purpose"] = json!(purpose);
        }
        if let Some(directory) = &self.directory {
            value["directory"] = json!(directory);
        }
        let (outcome, code, reason) = match &self.outcome {
            Outcome::Running => ("running", None, None),
            Outcome::Exited(code) => ("exited", Some(*code), None),
            Outcome::Ended(reason) => ("ended", None, Some(reason)),
            Outcome::Stopped => ("stopped", None, None),
            Outcome::NotStarted(reason) => ("not-started", None, Some(reason)),
        };
        value["outcome"] = json!(outcome);
        if let Some(code) = code {
            value["exitCode"] = json!(code);
        }
        if let Some(reason) = reason {
            value["reason"] = json!(reason);
        }
        value
    }

    /// One read from `value` leniently: `None` without a program or a known outcome; its text cut to its bound.
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().map(cut);
        let reason = || text("reason").unwrap_or_default();
        let outcome = match value["outcome"].as_str()? {
            "running" => Outcome::Running,
            "exited" => Outcome::Exited(i32::try_from(value["exitCode"].as_i64()?).ok()?),
            "ended" => Outcome::Ended(reason()),
            "stopped" => Outcome::Stopped,
            "not-started" => Outcome::NotStarted(reason()),
            _ => return None,
        };
        Some(Started {
            program: text("program").filter(|program| !program.is_empty())?,
            purpose: text("purpose"),
            directory: text("directory"),
            outcome,
        })
    }
}

/// `text`, cut to [`MAX_FIELD_CHARS`] characters with an ellipsis.
fn cut(text: &str) -> String {
    match text.char_indices().nth(MAX_FIELD_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// A start the code that made it may say the end of.
#[derive(Clone, Copy, Debug)]
pub struct Start(u64);

impl Start {
    /// It ended with `status`.
    pub fn ended(self, status: ExitStatus) {
        update(self.0, Outcome::of(status));
    }

    /// The code that started it stopped it.
    pub fn stopped(self) {
        update(self.0, Outcome::Stopped);
    }
}

/// Records a start of `program` for `purpose` in `directory`: this process's when `None`, and relative to it when
/// relative.
pub(super) fn record(program: &OsStr, purpose: Option<&str>, directory: Option<&Path>, outcome: Outcome) -> Start {
    let directory = match directory {
        Some(directory) if directory.is_absolute() => Some(directory.to_path_buf()),
        Some(directory) => std::env::current_dir().ok().map(|current| current.join(directory)),
        None => std::env::current_dir().ok(),
    };
    let started = Started {
        program: cut(&program.to_string_lossy()),
        purpose: purpose.map(cut),
        directory: directory.map(|directory| cut(&directory.to_string_lossy())),
        outcome,
    };
    Start(keep(started))
}

/// Records that `program`, for `purpose` in `directory`, couldn't start, for `reason`: refused by a lookup of the SDK's
/// own before it reached [`super::launch`].
pub(crate) fn not_started(program: &str, purpose: Option<&str>, directory: &Path, reason: &str) {
    record(OsStr::new(program), purpose, Some(directory), Outcome::NotStarted(cut(reason)));
}

/// Takes `started` off `document`, the extraction a helper this process ran wrote (a program speaking the protocol, whose
/// output the extractor reads itself), adding its starts to this process's record after the helper's own. Run the helper
/// with [`REPORT_STARTED`] set when [`reporting`], so it reports them.
pub fn adopt_reported(document: &mut Map<String, Value>) {
    adopt(take_started(document));
}

/// Adds the starts that a program this process started reported itself (a helper speaking the protocol), after that
/// program's own.
pub(crate) fn adopt(reported: Vec<Started>) {
    for started in reported {
        keep(started);
    }
}

fn keep(started: Started) -> u64 {
    let number = NEXT.fetch_add(1, Ordering::SeqCst);
    let mut starts = STARTS.lock().unwrap_or_else(|error| error.into_inner());
    starts.push_back((number, started));
    while starts.len() > MAX_STARTED {
        starts.pop_front();
    }
    number
}

fn update(number: u64, outcome: Outcome) {
    let mut starts = STARTS.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((_, started)) = starts.iter_mut().find(|(kept, _)| *kept == number) {
        started.outcome = outcome;
    }
}

/// The starts this process recorded, oldest first: at most [`MAX_STARTED`], the latest.
pub fn started() -> Vec<Started> {
    STARTS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .map(|(_, started)| started.clone())
        .collect()
}

/// Whether the runner asked for `started`: [`REPORT_STARTED`] is `1`.
pub fn reporting() -> bool {
    std::env::var_os(REPORT_STARTED).is_some_and(|value| value == "1")
}

/// Takes `started` off an extraction (or failure report) `document`, returning those it can read: at most
/// [`MAX_STARTED`], the latest.
pub fn take_started(document: &mut Map<String, Value>) -> Vec<Started> {
    document.remove("started").map(|started| readable(&started)).unwrap_or_default()
}

/// The `started` of the failure report on `stdout`: none when it isn't one.
pub fn read_started(stdout: &[u8]) -> Vec<Started> {
    if crate::read_failure_report(stdout).is_none() {
        return Vec::new();
    }
    match serde_json::from_slice::<Value>(stdout) {
        Ok(report) => readable(&report["started"]),
        Err(_) => Vec::new(),
    }
}

/// The starts `value` lists that can be read, at most the latest [`MAX_STARTED`].
fn readable(value: &Value) -> Vec<Started> {
    let read: Vec<Started> = value.as_array().into_iter().flatten().filter_map(Started::from_json).collect();
    let skipped = read.len().saturating_sub(MAX_STARTED);
    read.into_iter().skip(skipped).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_reads_back_as_it_was_written() {
        for outcome in [
            Outcome::Running,
            Outcome::Exited(3),
            Outcome::Ended("signal: 9 (SIGKILL)".into()),
            Outcome::Stopped,
            Outcome::NotStarted("No such file or directory".into()),
        ] {
            let started = Started {
                program: "/usr/bin/git".into(),
                purpose: Some("Reading the revision".into()),
                directory: Some("/work".into()),
                outcome,
            };
            assert_eq!(Started::from_json(&started.json()), Some(started));
        }
    }

    #[test]
    fn a_start_without_a_program_or_a_known_outcome_is_left_out() {
        let mut document = json!({"started": [
            {"outcome": "running"},
            {"program": "git", "outcome": "crashed"},
            {"program": "git", "outcome": "exited"},
            {"program": "git", "outcome": "exited", "exitCode": 0},
        ]});
        let read = take_started(document.as_object_mut().unwrap());
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].outcome, Outcome::Exited(0));
        assert!(document.get("started").is_none());
    }

    #[test]
    fn only_the_latest_are_read_and_each_is_cut() {
        let long = "p".repeat(MAX_FIELD_CHARS + 10);
        let listed: Vec<Value> = (0..MAX_STARTED + 5)
            .map(|index| json!({"program": format!("{long}{index}"), "outcome": "stopped"}))
            .collect();
        let read = readable(&Value::Array(listed));
        assert_eq!(read.len(), MAX_STARTED);
        assert!(read[0].program.ends_with('…'));
        assert_eq!(read[0].program.chars().count(), MAX_FIELD_CHARS + 1);
    }
}
