//! A sweep's progress on stderr, for `explore --sweep` and `adopt`.

use serde_json::Value;
use std::io::{self, IsTerminal};

/// A sweep's progress on stderr, as its cells come in: a terminal sees a counter; anything else (an agent reading
/// --json) a line per change swept. Only cells actually swept count: those reused from the latest sweep's results
/// (all reported before any is swept) are left out, and so are the changes they cover whole, which the reuse notes
/// count once instead. A change is swept once every ready projection that samples it has its cell.
pub(super) struct SweepProgress {
    terminal: bool,
    /// Each change's commit.
    changes: Vec<String>,
    sampling: Option<crate::sweep::sample::Sampling>,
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
    /// Changes every ready projection that samples them has a cell on, at least one of them swept.
    finished: usize,
    /// Whether the terminal's counter line was shown.
    shown: bool,
}

impl SweepProgress {
    pub(super) fn new(changes: &[crate::sweep::Change], sampling: Option<&crate::sweep::sample::Sampling>) -> Self {
        Self {
            terminal: io::stderr().is_terminal(),
            changes: changes.iter().map(|change| change.after.clone()).collect(),
            sampling: sampling.cloned(),
            state: std::sync::Mutex::default(),
        }
    }

    /// Reports `cell`, given the sweep's projection rows so far.
    pub(super) fn report(&self, rows: &[Value], cell: &crate::sweep::Cell) {
        let ready = ready(rows);
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let after = cell.value["after"].as_str().unwrap_or_default().to_owned();
        let counted = state.cells.entry(after.clone()).or_default();
        if cell.reused {
            counted.0 += 1;
            state.reused += 1;
            return;
        }
        counted.1 += 1;
        let finished = counted.0 + counted.1 == self.expected(&ready, &after);
        state.swept += 1;
        state.finished += usize::from(finished);
        let changes = self.to_sweep(&ready, &state);
        if self.terminal {
            let cells: usize = self.changes.iter().map(|change| self.expected(&ready, change)).sum();
            eprint!("\rSwept {} of {}", state.swept, cells.saturating_sub(state.reused));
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
        let ready = ready(rows);
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let changes = self.to_sweep(&ready, &state);
        crate::signals::Interrupted::new(format!(
            "Interrupted after {} of {changes} {}, {consequence}",
            state.finished,
            if changes == 1 { "change" } else { "changes" }
        ))
    }

    /// The cells a change has once it is swept: one per ready projection that samples it.
    fn expected(&self, ready: &[&str], after: &str) -> usize {
        ready
            .iter()
            .filter(|id| self.sampling.as_ref().is_none_or(|sampling| sampling.includes(id, after)))
            .count()
    }

    /// Changes some projection still needs swept: those whose reused cells don't cover every projection sampling them.
    fn to_sweep(&self, ready: &[&str], state: &Progress) -> usize {
        self.changes
            .iter()
            .filter(|change| {
                let expected = self.expected(ready, change);
                expected > 0 && state.cells.get(*change).is_none_or(|(reused, _)| *reused < expected)
            })
            .count()
    }

    /// Ends the terminal's counter line, once it has shown one.
    pub(super) fn finish(&self) {
        if self.terminal && self.state.lock().unwrap_or_else(|error| error.into_inner()).shown {
            eprintln!();
        }
    }
}

/// The ready projections among a sweep's rows so far.
fn ready(rows: &[Value]) -> Vec<&str> {
    rows.iter()
        .filter(|row| row["status"] == "ready")
        .filter_map(|row| row["projection"].as_str())
        .collect()
}
