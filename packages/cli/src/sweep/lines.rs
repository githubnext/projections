//! `explore --sweep --json-lines`: a sweep on stdout as JSON Lines while it
//! runs, so a long sweep shows its results as they come and a killed one
//! leaves those it finished. Each line is written whole and flushed at once: a
//! `start` line with the changes and notes; a `cell` line per projection and
//! change; a `projection` line per candidate once it's finished (at once when
//! it can't run, else after its last change, with its signal so far); then the
//! `summary`, the `--json` document.

use super::signal::{self, Tally};
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, Write},
    sync::Mutex,
};

/// A projection row with its tally across the sweep, when it was ready: its
/// `signal`, and how many changes it `changed`, only moved versions on
/// (`versionOnly`) and `failed` on.
pub fn signalled(row: &Value, tally: Option<Tally>) -> Value {
    let mut row = row.clone();
    if let Some(tally) = tally {
        row["signal"] = json!(tally.signal.name());
        row["changed"] = json!(tally.changed);
        row["versionOnly"] = json!(tally.versions);
        row["failed"] = json!(tally.failed);
    }
    row
}

/// A sweep's JSON Lines on stdout.
pub struct Lines {
    changes: usize,
    /// Candidates whose `projection` line was written.
    finished: Mutex<BTreeSet<String>>,
    /// The first write that failed, reported once the sweep ends.
    error: Mutex<Option<io::Error>>,
}

impl Lines {
    /// Lines for a sweep of `changes` changes, starting with the `start` line.
    pub fn start(changes: Value, notes: &[String]) -> Self {
        let lines = Self {
            changes: changes.as_array().map_or(0, Vec::len),
            finished: Mutex::default(),
            error: Mutex::default(),
        };
        lines.write(json!({"type": "start", "format": "projections.sweep", "version": 0, "changes": changes, "notes": notes}));
        lines
    }

    /// Writes `line` with its newline in one write, and flushes it.
    fn write(&self, line: Value) {
        let mut bytes = serde_json::to_vec(&line).expect("a JSON value serializes");
        bytes.push(b'\n');
        let mut stdout = io::stdout().lock();
        if let Err(error) = stdout.write_all(&bytes).and_then(|()| stdout.flush()) {
            self.error.lock().unwrap().get_or_insert(error);
        }
    }

    /// A projection's row: a candidate that can't run (it needs --trust, or
    /// failed to prepare) is finished.
    pub fn row(&self, row: &Value) {
        if row["status"] != "ready" {
            self.finished(row);
        }
    }

    /// The latest of `cells`, and its projection once it has a cell for every change.
    pub fn cell(&self, rows: &[Value], cells: &[Value]) {
        let Some(cell) = cells.last() else { return };
        let mut line = cell.clone();
        line["type"] = json!("cell");
        self.write(line);
        let id = cell["projection"].as_str().unwrap_or_default();
        if cells.iter().filter(|cell| cell["projection"] == id).count() < self.changes {
            return;
        }
        if let Some(row) = rows.iter().find(|row| row["projection"] == id) {
            self.finished(&signalled(row, Some(signal::tally(id, cells))));
        }
    }

    /// Writes a candidate's `projection` line, unless it was written already.
    fn finished(&self, row: &Value) {
        let id = row["projection"].as_str().unwrap_or_default().to_owned();
        if self.finished.lock().unwrap().insert(id) {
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
        match self.error.lock().unwrap().take() {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }
}
