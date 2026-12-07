//! What a sweep says about each projection: how often it changed across the
//! swept changes, and so whether it singles out the changes that reshape the
//! system it shows. A projection that sampled its changes from those touching
//! its files ([`super::sample`]) is judged by both rates: how often changes
//! touch it, times how often the sampled ones changed it. The Inspector's
//! Explore view judges the same way, for sweeps that don't sample
//! (packages/host/inspector/src/sweep/stats.ts); keep the two together.
//!
//! Two kinds of change count for less. One that only moved versions
//! (`versionOnly` cells) doesn't count as a change at all. One a bot made
//! (`bot` cells, see [`super::bots`]) counts as a quarter of a change ([`BOT_SHARE`]),
//! both when it changed and when it didn't; and once a sweep has judged a
//! projection on enough changes people made ([`JUDGED_FROM`]), changing only on
//! bot changes leaves it quiet. Ranking is all these change: extractions,
//! comparisons and pictures are the same for every change.

use super::sample::Touch;
pub use super::wording::{advice, note};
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
    /// How often changes touch it, when it sampled its changes from those that do.
    pub touch: Option<Touch>,
    /// Changes it was swept on though they touched none of its relevance hints (`outsideHints` cells), not failed:
    /// they check the hints, so none of them is judged.
    pub beyond_hints: usize,
    /// Of those, the ones it changed on: its hints miss files it reads.
    pub changed_beyond_hints: usize,
    /// Changes outside its relevance hints it failed on, which checked nothing.
    pub failed_beyond_hints: usize,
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

/// The tally of `projection`'s cells, given how often changes touch it (`touch`) when it sampled them from those that
/// do: it changes on about (touching / window) × (changed / judged) of the window's changes, its changes weighted as
/// [`Tally::weighted_changed`] says, and it is judged on that. With no change touching it, it is `quiet`; having swept
/// every change that touches it, it is judged however few. Cells of changes outside its relevance hints
/// (`outsideHints`) are counted apart ([`Tally::beyond_hints`], [`Tally::failed_beyond_hints`]) and judge nothing.
pub fn tally<'a>(projection: &str, cells: impl IntoIterator<Item = &'a Value>, touch: Option<Touch>) -> Tally {
    let (mut changed, mut bots, mut versions, mut judged, mut bots_judged, mut failed) = (0, 0, 0, 0, 0, 0);
    let (mut added, mut removed, mut absent) = (0, 0, 0);
    let (mut beyond_hints, mut changed_beyond_hints, mut failed_beyond_hints) = (0, 0, 0);
    for cell in cells.into_iter().filter(|cell| cell["projection"] == projection) {
        // A change outside its relevance hints only checks them: its rate is judged on the changes that touch them.
        if cell["outsideHints"] == true {
            if cell["status"] == "failed" {
                failed_beyond_hints += 1;
            } else {
                beyond_hints += 1;
                changed_beyond_hints += usize::from(cell["status"] == "changed");
            }
            continue;
        }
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
        touch,
        beyond_hints,
        changed_beyond_hints,
        failed_beyond_hints,
    };
    let (weighted, of) = (tally.weighted_changed(), tally.weighted_judged());
    // Without sampling, every change of the window touches it.
    let (touching, window) = touch.map_or((judged, judged), |touch| (touch.touching, touch.window));
    // Every change that touches it was swept, so its rate is known however few there were.
    let whole = touch.is_some() && judged + added + removed + absent == touching && window >= JUDGED_FROM;
    // Any failure is said, never read as a projection that showed nothing.
    tally.signal = if touch.is_some_and(|touch| touch.touching == 0) {
        Signal::Quiet
    } else if failed > 0 && judged + added + removed + absent == 0 {
        Signal::Failed
    } else if failed > 0 {
        Signal::Partial
    } else if judged < JUDGED_FROM && !whole {
        Signal::Unknown
    } else if changed == 0 || (changed == bots && judged - bots_judged >= JUDGED_FROM) {
        Signal::Quiet
    } else if weighted * touching * 5 >= of * window * 4 {
        Signal::Noisy
    } else if weighted * touching * 4 <= of * window {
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
            .then(y.weighted_changed().cmp(&x.weighted_changed()))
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
