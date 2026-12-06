//! What a sweep says about each projection: how often it changed across the
//! swept changes, and so whether it singles out the changes that reshape the
//! system it shows. The Inspector's Explore view judges the same way
//! (packages/host/inspector/src/sweep/stats.ts); keep the two together.
//!
//! Two kinds of change count for less. One that only moved versions
//! (`versionOnly` cells) doesn't count as a change at all. One a bot made
//! (`bot` cells, see [`super::bots`]) counts as a quarter of a change ([`BOT_SHARE`]),
//! both when it changed and when it didn't; and once a sweep has judged a
//! projection on enough changes people made ([`JUDGED_FROM`]), changing only on
//! bot changes leaves it quiet. Ranking is all these change: extractions,
//! comparisons and pictures are the same for every change.

use serde_json::Value;

/// Below this many judged changes (swept, not failed, and with what it describes on both sides), a projection isn't
/// judged.
pub const JUDGED_FROM: usize = 4;

/// How much a bot change counts, as a share of a change people made: a quarter (1 / `BOT_SHARE`). A dependency bump,
/// translation sync or release commit says little about what a projection shows of the work a repository's people
/// do, but not nothing: a bump can still reshape a dependency graph. A quarter keeps a run of them (the 7 bumps of 20
/// changes a busy repository's Renovate makes) from deciding a projection's signal, which then rests on the changes
/// people made, while a projection that changes on every bot change and every other change stays noisy.
pub const BOT_SHARE: usize = 4;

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
    /// Never changed, apart from versions, or only on bot changes.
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
    /// Of those, the bot changes (`bot` cells).
    pub bots: usize,
    /// Changes where only versions moved (`versionOnly` cells): a bump, not a change in what it shows.
    pub versions: usize,
    /// Changes it was extracted on both sides of, with what it describes present on both, whether or not it changed.
    pub judged: usize,
    /// Of those, the bot changes.
    pub bots_judged: usize,
    pub failed: usize,
    /// Changes that added what it describes (`presence: "added"` cells): every item shows as added, which says nothing
    /// about how often it changes, so they aren't judged.
    pub added: usize,
    /// Changes that removed what it describes (`presence: "removed"`), not judged either.
    pub removed: usize,
    /// Changes at whose revisions what it describes doesn't exist (`presence: "absent"`): nothing to compare.
    pub absent: usize,
    pub signal: Signal,
}

impl Tally {
    /// Changes it changed on, weighted: each bot change counts as 1 / [`BOT_SHARE`] of a change. In shares.
    pub fn weighted_changed(&self) -> usize {
        (self.changed - self.bots) * BOT_SHARE + self.bots
    }

    /// Changes it was judged on, weighted as [`Tally::weighted_changed`] is.
    pub fn weighted_judged(&self) -> usize {
        (self.judged - self.bots_judged) * BOT_SHARE + self.bots_judged
    }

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

/// The tally of `projection`'s cells.
pub fn tally<'a>(projection: &str, cells: impl IntoIterator<Item = &'a Value>) -> Tally {
    let (mut changed, mut bots, mut versions, mut judged, mut bots_judged, mut failed) = (0, 0, 0, 0, 0, 0);
    let (mut added, mut removed, mut absent) = (0, 0, 0);
    for cell in cells.into_iter().filter(|cell| cell["projection"] == projection) {
        let bot = cell["bot"] == true;
        match (cell["status"].as_str(), cell["presence"].as_str()) {
            (Some("failed"), _) => failed += 1,
            // A change that adds or removes what it describes changes every item; one without it on either side has
            // nothing to compare. Neither says how often it changes, so neither is judged, whoever made it and whether
            // or not only versions moved.
            (_, Some("added")) => added += 1,
            (_, Some("removed")) => removed += 1,
            (_, Some("absent")) => absent += 1,
            (status, _) => {
                judged += 1;
                bots_judged += usize::from(bot);
                match status {
                    Some("changed") if cell["versionOnly"] == true => versions += 1,
                    Some("changed") => {
                        changed += 1;
                        bots += usize::from(bot);
                    }
                    _ => {}
                }
            }
        }
    }
    let mut tally = Tally {
        changed,
        bots,
        versions,
        judged,
        bots_judged,
        failed,
        added,
        removed,
        absent,
        signal: Signal::Unknown,
    };
    let (weighted, of) = (tally.weighted_changed(), tally.weighted_judged());
    // Any failure is said, never read as a projection that showed nothing.
    tally.signal = if failed > 0 && judged + added + removed + absent == 0 {
        Signal::Failed
    } else if failed > 0 {
        Signal::Partial
    } else if judged < JUDGED_FROM {
        Signal::Unknown
    } else if changed == 0 || (changed == bots && judged - bots_judged >= JUDGED_FROM) {
        Signal::Quiet
    } else if weighted * 5 >= of * 4 {
        Signal::Noisy
    } else if weighted * 4 <= of {
        Signal::Rare
    } else {
        Signal::Steady
    };
    tally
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
        Signal::Quiet if tally.bots > 0 => Some(format!(
            "changed only on bot updates ({} of them), never on the {} other changes: nothing characteristic to show",
            tally.bots,
            tally.judged - tally.bots_judged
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
        Signal::Unknown if tally.outside() > 0 => Some(format!(
            "what it describes isn't on both sides of most of these changes ({}), so it isn't judged: --last N sweeps more",
            tally.presence_text().unwrap_or_default()
        )),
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
            .then(y.weighted_changed().cmp(&x.weighted_changed()))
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
            .filter(|(_, tally)| {
                tally.is_some_and(|tally| tally.signal == Signal::Quiet && tally.bots == 0 && (tally.versions > 0) == bumped)
            })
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
    let botted = names_where(ranked, |tally| tally.signal == Signal::Quiet && tally.bots > 0);
    if !botted.is_empty() {
        lines.push(format!("Changed only on bot updates: {}.", botted.join(", ")));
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
    if worth.is_empty() && !(noisy.is_empty() && quiet.is_empty() && bumped.is_empty() && botted.is_empty()) {
        lines.push(
            "None of these singles out particular changes: build a projection of what this repository is about (projections help agents create-projection)."
                .to_owned(),
        );
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// The projections whose tallies `wanted` accepts, in ranked order.
fn names_where<'a>(ranked: &[(&'a Value, Option<Tally>)], wanted: impl Fn(&Tally) -> bool) -> Vec<&'a str> {
    ranked
        .iter()
        .filter(|(_, tally)| tally.as_ref().is_some_and(&wanted))
        .filter_map(|(row, _)| row["projection"].as_str())
        .collect()
}
