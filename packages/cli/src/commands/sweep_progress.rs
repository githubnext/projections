//! A sweep's progress on stderr, for `explore --sweep` and `adopt`.

use serde_json::Value;
use std::io::{self, IsTerminal};

/// A sweep's progress on stderr, as its cells come in: a terminal sees a counter; anything else (an agent reading
/// --json) a line per change swept. Only cells actually swept count: those reused from the latest sweep's results
/// (all reported before any is swept) are left out, and so are the changes they cover whole, which the reuse notes
/// count once instead.
pub(super) struct SweepProgress {
    terminal: bool,
    changes: usize,
    state: std::sync::Mutex<Progress>,
}

/// What a sweep's progress has seen so far.
#[derive(Default)]
struct Progress {
    /// Cells reused, and swept.
    reused: usize,
    swept: usize,
    /// Each change's cells so far, by its commit: reused, and swept.
    cells: std::collections::HashMap<String, (usize, usize)>,
    /// Changes every ready projection has a cell on, at least one of them swept.
    finished: usize,
    /// Whether the terminal's counter line was shown.
    shown: bool,
}

impl SweepProgress {
    pub(super) fn new(changes: usize) -> Self {
        Self {
            terminal: io::stderr().is_terminal(),
            changes,
            state: std::sync::Mutex::default(),
        }
    }

    /// Reports `cell`, given the sweep's projection rows so far.
    pub(super) fn report(&self, rows: &[Value], cell: &crate::sweep::Cell) {
        let ready = rows.iter().filter(|row| row["status"] == "ready").count();
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let after = cell.value["after"].as_str().unwrap_or_default().to_owned();
        let counted = state.cells.entry(after).or_default();
        if cell.reused {
            counted.0 += 1;
            state.reused += 1;
            return;
        }
        counted.1 += 1;
        let finished = counted.0 + counted.1 == ready;
        state.swept += 1;
        state.finished += usize::from(finished);
        // Changes some projection still needs swept: those whose reused cells don't cover every ready projection.
        let reused_whole = state.cells.values().filter(|(reused, _)| *reused >= ready).count();
        let changes = self.changes - reused_whole;
        if self.terminal {
            eprint!("\rSwept {} of {}", state.swept, (ready * self.changes).saturating_sub(state.reused));
            state.shown = true;
        } else if finished {
            eprintln!(
                "Swept {} of {changes} {}",
                state.finished,
                if changes == 1 { "change" } else { "changes" }
            );
        }
    }

    /// What a sweep stopped by a shutdown request did, given its rows: `Interrupted after 9 of 20 changes, ` and
    /// `consequence`.
    pub(super) fn interrupted(&self, rows: &[Value], consequence: &str) -> crate::signals::Interrupted {
        let ready = rows.iter().filter(|row| row["status"] == "ready").count();
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let reused_whole = state.cells.values().filter(|(reused, _)| ready > 0 && *reused >= ready).count();
        let changes = self.changes - reused_whole;
        crate::signals::Interrupted::new(format!(
            "Interrupted after {} of {changes} {}, {consequence}",
            state.finished,
            if changes == 1 { "change" } else { "changes" }
        ))
    }

    /// Ends the terminal's counter line, once it has shown one.
    pub(super) fn finish(&self) {
        if self.terminal && self.state.lock().unwrap_or_else(|error| error.into_inner()).shown {
            eprintln!();
        }
    }
}
