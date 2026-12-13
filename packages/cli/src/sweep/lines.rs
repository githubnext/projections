//! `explore --sweep --json-lines`: a sweep on stdout as JSON Lines while it
//! runs, so a long sweep shows its results as they come and a killed one
//! leaves those it finished. Each line is written in one call and flushed at
//! once. A line is complete once its newline is written; killed mid-write, a
//! long line (over the 4 KiB a pipe takes whole) can be left without one,
//! which readers discard. The lines: a `start` line with the changes, how many
//! the window held (`window`), the candidates left out (`notSwept`) and the
//! notes; a `cell` line per projection and change it sampled; a `projection`
//! line per candidate once it's finished (at once when it can't run or no
//! change touched its files, else after its last sampled change, with its
//! signal so far); then the `summary`, the `--json` document.

use super::signal::{self, Tally};
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// A projection row with its tally across the sweep, when it was ready: its
/// `signal`, and how many changes it `changed` (of them, `bots` a bot made),
/// only moved versions on (`versionOnly`) and `failed` on, and its `presence` counts; for one sampled by its relevance
/// hints, how many of the changes it sampled outside them it changed on (`changedOutsideHints`) and failed on
/// (`failedOutsideHints`); and, for a candidate
/// whose extractor's candidates were capped, how many of the window's changes `touched` its project.
/// A candidate whose every extraction failed (of `cells`) is `blocked` instead, with its first error and no signal
/// ([`super::blocked`]).
pub fn signalled(row: &Value, tally: Option<Tally>, touched: &HashMap<String, usize>, cells: &[Value]) -> Value {
    let mut row = row.clone();
    if let Some(touched) = row["projection"].as_str().and_then(|id| touched.get(id)) {
        row["touched"] = json!(touched);
    }
    // A row that failed before any change is `failed`, as one that failed on every change is.
    if let Some(signal) = super::signal::of_row(&row, tally.as_ref()) {
        row["signal"] = json!(signal.name());
    }
    if let Some(tally) = tally {
        row["changed"] = json!(tally.changed);
        row["bots"] = json!(tally.bots);
        row["versionOnly"] = json!(tally.versions);
        row["failed"] = json!(tally.failed);
        if row.get("outsideHints").is_some() {
            row["changedOutsideHints"] = json!(tally.changed_beyond_hints);
            row["failedOutsideHints"] = json!(tally.failed_beyond_hints);
        }
        super::presence::annotate(&mut row, &tally);
        super::blocked::mark(&mut row, &tally, cells);
    }
    row
}

/// A sweep's JSON Lines on stdout, or nothing when the sweep isn't streamed.
pub struct Lines {
    /// Whether the sweep is streamed: when not, every line is left out.
    streamed: bool,
    changes: usize,
    /// How many changes the projections sampled theirs from.
    window: Option<usize>,
    /// How many swept changes touched each capped candidate's project, by ID.
    touched: HashMap<String, usize>,
    /// Candidates whose `projection` line was written, with the status it gave.
    finished: Mutex<HashMap<String, String>>,
    /// The first write that failed, reported once the sweep ends.
    error: Mutex<Option<io::Error>>,
    /// The sweep's cancellation, set when a write fails: with no one reading, running on is wasted.
    cancel: Arc<AtomicBool>,
}

impl Lines {
    /// Lines for a sweep, when `streamed`, starting with the `start` line:
    /// `start` holds its `changes`, `window`, `notSwept` and `notes`. A failed write
    /// cancels the sweep through `cancel`.
    pub fn start(streamed: bool, mut start: Value, touched: HashMap<String, usize>, cancel: Arc<AtomicBool>) -> Self {
        let lines = Self {
            streamed,
            changes: start["changes"].as_array().map_or(0, Vec::len),
            window: start["window"].as_u64().and_then(|window| usize::try_from(window).ok()),
            touched,
            finished: Mutex::default(),
            error: Mutex::default(),
            cancel,
        };
        start["type"] = json!("start");
        start["format"] = json!("projections.sweep");
        start["version"] = json!(0);
        lines.write(start);
        lines
    }

    /// Writes `line` with its newline in one call, and flushes it. After a
    /// write fails (the reader went away, say), cancels the sweep and writes
    /// nothing more.
    fn write(&self, line: Value) {
        let mut error = self.error.lock().unwrap();
        if !self.streamed || error.is_some() {
            return;
        }
        let mut bytes = serde_json::to_vec(&line).expect("a JSON value serializes");
        bytes.push(b'\n');
        let mut stdout = io::stdout().lock();
        if let Err(failure) = stdout.write_all(&bytes).and_then(|()| stdout.flush()) {
            *error = Some(failure);
            self.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// A projection's row: a candidate that can't run (it needs --trust, or
    /// failed to prepare) is finished, as is one that sampled no change (none
    /// touched its files), and one reported again once the sweep ends because
    /// it stopped on timeouts (`timedOut`).
    pub fn row(&self, row: &Value) {
        if row["status"] != "ready" {
            self.finished(&signalled(row, None, &self.touched, &[]));
        } else if row["sampled"] == 0 && row["outsideHints"].as_u64().unwrap_or(0) == 0 {
            let id = row["projection"].as_str().unwrap_or_default();
            let tally = signal::tally(id, std::iter::empty(), signal::touch(row, self.window));
            self.finished(&signalled(row, Some(tally), &self.touched, &[]));
        }
    }

    /// The latest of `cells`, and its projection once it has a cell for every
    /// change, unless it stopped on timeouts (it has `skipped` cells): its
    /// `timedOut` row comes once the sweep ends.
    pub fn cell(&self, rows: &[Value], cells: &[Value]) {
        let Some(cell) = cells.last() else { return };
        let mut line = cell.clone();
        line["type"] = json!("cell");
        self.write(line);
        let id = cell["projection"].as_str().unwrap_or_default();
        let Some(row) = rows.iter().find(|row| row["projection"] == id) else {
            return;
        };
        // Its changes outside its relevance hints too.
        let sampled = row["sampled"].as_u64().map_or(self.changes, |sampled| {
            sampled as usize + row["outsideHints"].as_u64().unwrap_or(0) as usize
        });
        let mine: Vec<&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
        if mine.len() < sampled || mine.iter().any(|cell| cell["skipped"] == true) {
            return;
        }
        let tally = signal::tally(id, cells, signal::touch(row, self.window));
        self.finished(&signalled(row, Some(tally), &self.touched, cells));
    }

    /// Writes a candidate's `projection` line, unless it was written already;
    /// a `timedOut` row is written even so, replacing what an earlier line
    /// said (a candidate that stopped on its last revisions skipped none).
    fn finished(&self, row: &Value) {
        let id = row["projection"].as_str().unwrap_or_default().to_owned();
        let status = row["status"].as_str().unwrap_or_default().to_owned();
        let replaced = self.finished.lock().unwrap().insert(id, status.clone());
        if replaced.is_none_or(|earlier| status == "timedOut" && earlier != status) {
            let mut line = row.clone();
            line["type"] = json!("projection");
            self.write(line);
        }
    }

    /// Ends the lines with the `--json` document as the `summary`, after the
    /// `projection` line of any candidate the sweep stopped before finishing
    /// (it was cancelled), as it stands. Fails if any line couldn't be written.
    pub fn summary(&self, mut document: Value) -> Result<()> {
        for row in document["projections"].as_array().into_iter().flatten() {
            self.finished(row);
        }
        document["type"] = json!("summary");
        self.write(document);
        self.written()
    }

    /// Fails if any line couldn't be written: the reader went away, so the sweep stopped.
    pub fn written(&self) -> Result<()> {
        match self.error.lock().unwrap().take() {
            Some(error) => Err(anyhow::Error::from(error).context("Couldn't write the sweep's lines, so it stopped")),
            None => Ok(()),
        }
    }
}
