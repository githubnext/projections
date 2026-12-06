//! What a sweep says about each projection: how often it changed across the
//! swept changes, and so whether it singles out the changes that reshape the
//! system it shows. The Inspector's Explore view judges the same way
//! (packages/host/inspector/src/sweep/stats.ts); keep the two together.

use serde_json::Value;

/// Below this many judged changes (swept and not failed), a projection isn't judged.
pub const JUDGED_FROM: usize = 4;

/// A projection's signal across a sweep, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Signal {
    /// Changed on a quarter of the changes or fewer: the structural ones.
    Rare,
    Steady,
    /// Too few changes to judge.
    Unknown,
    /// Failed on some changes, so not judged: what it showed on the rest may not be all it would show.
    Partial,
    /// Changed on four in five changes or more: likely noise.
    Noisy,
    /// Never changed.
    Quiet,
    /// Failed on every change it was swept on.
    Failed,
}

impl Signal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rare => "rare",
            Self::Steady => "steady",
            Self::Unknown => "unknown",
            Self::Partial => "partial",
            Self::Noisy => "noisy",
            Self::Quiet => "quiet",
            Self::Failed => "failed",
        }
    }
}

/// One projection's tally across a sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    /// Changes it changed on, apart from those where only versions moved.
    pub changed: usize,
    /// Changes where only versions moved (`versionOnly` cells): a bump, not a change in what it shows.
    pub versions: usize,
    /// Changes it was extracted on both sides of, whether or not it changed.
    pub judged: usize,
    pub failed: usize,
    pub signal: Signal,
}

impl Tally {
    /// Changes it was swept on: judged or failed.
    pub fn swept(&self) -> usize {
        self.judged + self.failed
    }

    /// How many changes it failed on, of those it was swept on: `failed 13/20`.
    pub fn failed_text(&self) -> String {
        format!("failed {}/{}", self.failed, self.swept())
    }
}

/// The tally of `projection`'s cells.
pub fn tally<'a>(projection: &str, cells: impl IntoIterator<Item = &'a Value>) -> Tally {
    let (mut changed, mut versions, mut judged, mut failed) = (0, 0, 0, 0);
    for cell in cells.into_iter().filter(|cell| cell["projection"] == projection) {
        match cell["status"].as_str() {
            Some("failed") => failed += 1,
            Some("changed") if cell["versionOnly"] == true => {
                versions += 1;
                judged += 1;
            }
            Some("changed") => {
                changed += 1;
                judged += 1;
            }
            _ => judged += 1,
        }
    }
    // Any failure is said, never read as a projection that showed nothing.
    let signal = if failed > 0 && judged == 0 {
        Signal::Failed
    } else if failed > 0 {
        Signal::Partial
    } else if judged < JUDGED_FROM {
        Signal::Unknown
    } else if changed == 0 {
        Signal::Quiet
    } else if changed * 5 >= judged * 4 {
        Signal::Noisy
    } else if changed * 4 <= judged {
        Signal::Rare
    } else {
        Signal::Steady
    };
    Tally {
        changed,
        versions,
        judged,
        failed,
        signal,
    }
}

/// A sweep row's signal: its tally's when it ran, `failed` when it failed before any change was swept (its definition
/// is invalid, say), and none when it was skipped (it needs --trust) or timed out.
pub fn of_row(row: &Value, tally: Option<&Tally>) -> Option<Signal> {
    match tally {
        Some(tally) => Some(tally.signal),
        None => (row["status"] == "failed").then_some(Signal::Failed),
    }
}

/// What a tally means, in words, when it means something: why a noisy
/// projection is likely noise, that a quiet one showed nothing, and that one
/// that failed isn't judged.
pub fn note(tally: &Tally) -> Option<String> {
    match tally.signal {
        Signal::Failed => Some(format!(
            "failed on every one of these {} changes, so it shows nothing yet: fix the failure and sweep again",
            tally.swept()
        )),
        Signal::Partial => Some(format!(
            "failed on {} of {} changes, so it isn't judged: fix the failures and sweep again",
            tally.failed,
            tally.swept()
        )),
        Signal::Noisy => Some(format!(
            "likely noise: it changed on {} of {} changes, so it doesn't single out the ones that reshape what it shows. \
             Adopt it only if every change really does; for a custom extractor, look for data that changes for unrelated reasons",
            tally.changed, tally.judged
        )),
        Signal::Quiet if tally.versions > 0 => Some(format!(
            "only versions changed on these {} changes (a dependency or action bump on {} of them): nothing structural to show",
            tally.judged, tally.versions
        )),
        Signal::Quiet => Some(format!(
            "never changed on these {} changes: nothing to show unless older or larger changes touch what it reads (--last N sweeps more)",
            tally.judged
        )),
        Signal::Rare => Some("changes only on a few changes, likely the structural ones: worth a look".to_owned()),
        Signal::Steady | Signal::Unknown => None,
    }
}

/// Ready rows in signal order (rare, steady, unknown, partial, noisy, quiet, failed), then by
/// how often they changed and by ID; rows that didn't run come last, as they came.
pub fn ranked<'a>(rows: impl IntoIterator<Item = &'a Value>, cells: &[&Value]) -> Vec<(&'a Value, Option<Tally>)> {
    let mut ready: Vec<(&Value, Option<Tally>)> = Vec::new();
    let mut skipped = Vec::new();
    for row in rows {
        if row["status"] == "ready" {
            let id = row["projection"].as_str().unwrap_or_default();
            ready.push((row, Some(tally(id, cells.iter().copied()))));
        } else {
            skipped.push((row, None));
        }
    }
    ready.sort_by(|(a, x), (b, y)| {
        let (x, y) = (x.expect("ready rows are tallied"), y.expect("ready rows are tallied"));
        x.signal
            .cmp(&y.signal)
            .then(y.changed.cmp(&x.changed))
            .then(a["projection"].as_str().cmp(&b["projection"].as_str()))
    });
    ready.extend(skipped);
    ready
}

/// The closing advice for a ranked sweep: which projections are worth a look,
/// which are likely noise, which never changed and which failed.
pub fn advice(ranked: &[(&Value, Option<Tally>)]) -> String {
    let names = |wanted: &[Signal]| -> Vec<&str> {
        ranked
            .iter()
            .filter(|(_, tally)| tally.is_some_and(|tally| wanted.contains(&tally.signal)))
            .filter_map(|(row, _)| row["projection"].as_str())
            .collect()
    };
    let mut lines = Vec::new();
    let worth = names(&[Signal::Rare, Signal::Steady]);
    if !worth.is_empty() {
        lines.push(format!("Worth a look: {}.", worth.join(", ")));
    }
    let noisy = names(&[Signal::Noisy]);
    if !noisy.is_empty() {
        lines.push(format!("Likely noise (changed on nearly every change): {}.", noisy.join(", ")));
    }
    let quiet = |bumped: bool| -> Vec<&str> {
        ranked
            .iter()
            .filter(|(_, tally)| tally.is_some_and(|tally| tally.signal == Signal::Quiet && (tally.versions > 0) == bumped))
            .filter_map(|(row, _)| row["projection"].as_str())
            .collect()
    };
    let bumped = quiet(true);
    if !bumped.is_empty() {
        lines.push(format!(
            "Only versions changed (dependency or action bumps): {}.",
            bumped.join(", ")
        ));
    }
    let quiet = quiet(false);
    if !quiet.is_empty() {
        lines.push(format!("Never changed here: {}.", quiet.join(", ")));
    }
    let failed = |signal: Signal| -> Vec<String> {
        ranked
            .iter()
            .filter_map(|(row, tally)| Some((row["projection"].as_str()?, tally.filter(|tally| tally.signal == signal)?)))
            .map(|(id, tally)| format!("{id} ({})", tally.failed_text()))
            .collect()
    };
    let partial = failed(Signal::Partial);
    if !partial.is_empty() {
        lines.push(format!("Failed on some changes, so not judged: {}.", partial.join(", ")));
    }
    let failed = failed(Signal::Failed);
    if !failed.is_empty() {
        lines.push(format!("Failed on every change: {}.", failed.join(", ")));
    }
    let unswept: Vec<&str> = ranked
        .iter()
        .filter(|(row, tally)| tally.is_none() && of_row(row, None) == Some(Signal::Failed))
        .filter_map(|(row, _)| row["projection"].as_str())
        .collect();
    if !unswept.is_empty() {
        lines.push(format!("Failed before sweeping any change: {}.", unswept.join(", ")));
    }
    if worth.is_empty() && !(noisy.is_empty() && quiet.is_empty() && bumped.is_empty()) {
        lines.push(
            "None of these singles out particular changes: build a projection of what this repository is about (projections help agents create-projection)."
                .to_owned(),
        );
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}
