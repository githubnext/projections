//! What a sweep says about each projection: how often it changed across the
//! swept changes, and so whether it singles out the changes that reshape the
//! system it shows. A projection that sampled its changes from those touching
//! its files ([`super::sample`]) is judged by both rates: how often changes
//! touch it, times how often the sampled ones changed it. The Inspector's
//! Explore view judges the same way, for sweeps that don't sample
//! (packages/host/inspector/src/sweep/stats.ts); keep the two together.

use super::sample::Touch;
use serde_json::Value;

/// Below this many judged changes (swept, not failed, and with what it describes on both sides), a projection isn't
/// judged.
pub const JUDGED_FROM: usize = 4;

/// A projection's signal across a sweep, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Signal {
    /// Changed on a quarter of the changes or fewer: the structural ones.
    Rare,
    Steady,
    /// Too few changes to judge, such as one whose subject is absent at most of them.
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
    /// Changes it was extracted on both sides of, with what it describes present on both, whether or not it changed.
    pub judged: usize,
    pub failed: usize,
    /// Changes that added what it describes (`presence: "added"` cells): every item shows as added, which says nothing
    /// about how often it changes, so they aren't judged.
    pub added: usize,
    /// Changes that removed what it describes (`presence: "removed"`), not judged either.
    pub removed: usize,
    /// Changes at whose revisions what it describes doesn't exist (`presence: "absent"`): nothing to compare.
    pub absent: usize,
    pub signal: Signal,
    /// How often changes touch it, when it sampled its changes from those that do.
    pub touch: Option<Touch>,
}

impl Tally {
    /// Changes it was swept on: judged, failed, or without what it describes on some side.
    pub fn swept(&self) -> usize {
        self.judged + self.failed + self.outside()
    }

    /// Changes it was extracted on that added or removed what it describes, or lacked it on both sides: not judged.
    pub fn outside(&self) -> usize {
        self.added + self.removed + self.absent
    }

    /// Those changes in words, when there are any: `added on 1, absent on 9`.
    pub fn presence_text(&self) -> Option<String> {
        let parts: Vec<String> = [("added", self.added), ("removed", self.removed), ("absent", self.absent)]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(word, count)| format!("{word} on {count}"))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// How many changes it failed on, of those it was swept on: `failed 13/20`.
    pub fn failed_text(&self) -> String {
        format!("failed {}/{}", self.failed, self.swept())
    }
}

/// The tally of `projection`'s cells, given how often changes touch it (`touch`) when it sampled them from those that
/// do: it changes on about (touching / window) × (changed / judged) of the window's changes, and it is judged on that.
/// With no change touching it, it is `quiet`; having swept every change that touches it, it is judged however few.
pub fn tally<'a>(projection: &str, cells: impl IntoIterator<Item = &'a Value>, touch: Option<Touch>) -> Tally {
    let (mut changed, mut versions, mut judged, mut failed) = (0, 0, 0, 0);
    let (mut added, mut removed, mut absent) = (0, 0, 0);
    for cell in cells.into_iter().filter(|cell| cell["projection"] == projection) {
        match (cell["status"].as_str(), cell["presence"].as_str()) {
            (Some("failed"), _) => failed += 1,
            // A change that adds or removes what it describes changes every item; one without it on either side has
            // nothing to compare. Neither says how often it changes.
            (_, Some("added")) => added += 1,
            (_, Some("removed")) => removed += 1,
            (_, Some("absent")) => absent += 1,
            (Some("changed"), _) if cell["versionOnly"] == true => {
                versions += 1;
                judged += 1;
            }
            (Some("changed"), _) => {
                changed += 1;
                judged += 1;
            }
            _ => judged += 1,
        }
    }
    // Without sampling, every change of the window touches it.
    let (touching, window) = touch.map_or((judged, judged), |touch| (touch.touching, touch.window));
    // Every change that touches it was swept, so its rate is known however few there were.
    let whole = touch.is_some() && judged + added + removed + absent == touching && window >= JUDGED_FROM;
    // Any failure is said, never read as a projection that showed nothing.
    let signal = if touch.is_some_and(|touch| touch.touching == 0) {
        Signal::Quiet
    } else if failed > 0 && judged + added + removed + absent == 0 {
        Signal::Failed
    } else if failed > 0 {
        Signal::Partial
    } else if judged < JUDGED_FROM && !whole {
        Signal::Unknown
    } else if changed == 0 {
        Signal::Quiet
    } else if changed * touching * 5 >= judged * window * 4 {
        Signal::Noisy
    } else if changed * touching * 4 <= judged * window {
        Signal::Rare
    } else {
        Signal::Steady
    };
    Tally {
        changed,
        versions,
        judged,
        failed,
        added,
        removed,
        absent,
        signal,
        touch,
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
            "likely noise: it changed on {} of {} changes{}, so it doesn't single out the ones that reshape what it shows. \
             Adopt it only if every change really does; for a custom extractor, look for data that changes for unrelated reasons",
            tally.changed,
            tally.judged,
            touched_text(tally)
        )),
        Signal::Quiet if tally.touch.is_some_and(|touch| touch.touching == 0) => Some(format!(
            "none of these {} changes touched its files, so it wasn't extracted: nothing to show unless older or other changes touch what it reads (--since sweeps more)",
            tally.touch.map_or(0, |touch| touch.window)
        )),
        Signal::Quiet if tally.versions > 0 => Some(format!(
            "only versions changed on these {} changes (a dependency or action bump on {} of them): nothing structural to show",
            tally.judged, tally.versions
        )),
        Signal::Quiet => Some(format!(
            "never changed on these {} changes{}: nothing to show unless older or larger changes touch what it reads (--last N sweeps more)",
            tally.judged,
            touched_text(tally)
        )),
        Signal::Rare => Some(format!(
            "changes only on a few changes{}, likely the structural ones: worth a look",
            touched_text(tally)
        )),
        Signal::Unknown if tally.outside() > 0 => Some(format!(
            "what it describes isn't on both sides of most of these changes ({}), so it isn't judged: --last N sweeps more",
            tally.presence_text().unwrap_or_default()
        )),
        Signal::Steady | Signal::Unknown => None,
    }
}

/// How often changes touch a sampling projection, said after its change rate: `, sampled from the 49 of 475 that
/// touched its files`; nothing when every change touches it.
fn touched_text(tally: &Tally) -> String {
    match tally.touch {
        Some(touch) if touch.touching < touch.window => {
            format!(", sampled from the {} of {} that touched its files", touch.touching, touch.window)
        }
        _ => String::new(),
    }
}

/// Ready rows in signal order (rare, steady, unknown, partial, noisy, quiet, failed), then by
/// how often they changed and by ID; rows that didn't run come last, as they came. A row with `touching` sampled its
/// changes from the `window`'s.
pub fn ranked<'a>(rows: impl IntoIterator<Item = &'a Value>, cells: &[&Value], window: Option<usize>) -> Vec<(&'a Value, Option<Tally>)> {
    let mut ready: Vec<(&Value, Option<Tally>)> = Vec::new();
    let mut skipped = Vec::new();
    for row in rows {
        if row["status"] == "ready" {
            let id = row["projection"].as_str().unwrap_or_default();
            ready.push((row, Some(tally(id, cells.iter().copied(), touch(row, window)))));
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

/// How often changes touch the projection of `row`, when it sampled its changes from the `window`'s that do.
pub fn touch(row: &Value, window: Option<usize>) -> Option<Touch> {
    Some(Touch {
        touching: usize::try_from(row["touching"].as_u64()?).ok()?,
        window: window?,
    })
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
