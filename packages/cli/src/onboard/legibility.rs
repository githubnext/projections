//! Whether a change's picture is legible enough to bookmark: the policy adopt
//! applies to every change it considers. A bookmark is a picture someone reads
//! change by change, so adopt passes over a change whose picture a renderer
//! can't present (more steps or items than the renderer SDK's limits) or that
//! draws too many changes to read.
//!
//! What is read is what the picture draws, after its renderer's folds and the
//! Changes scope, not how many items the comparison changed: a lockfile update
//! that moves three hundred transitive packages is a legible dependency graph
//! when the renderer folds them into the cards of the few packages that pull
//! them in. So a change whose comparison changed more than
//! [`MAX_READABLE_CHANGES`] items is drawn ([`super::drawing`]) and judged by
//! the changes its renderer says the picture draws (the renderer message
//! `drawn`), which every renderer must send with every paint. The fallback,
//! when nothing could draw it (no browser, say) and for a renderer that breaks
//! that contract (a bundle built before it), is the comparison's changed items.

use serde_json::Value;

pub use crate::snapshot::Drawn;

/// Most changes a bookmarked change's picture may draw: past a couple of hundred
/// (a regenerated lockfile, a deleted directory, a moved package drawn item by
/// item) it is a wall of colour, and the renderers' own limits are far higher.
/// Applied to what the picture draws when its renderer says, and otherwise to
/// the comparison's changed items.
pub const MAX_READABLE_CHANGES: u64 = 200;
/// Most step boundaries a renderer may declare: the renderer SDK's `rendererLimits.steps`.
pub const RENDERER_STEPS: u64 = 1000;
/// Most item IDs a host filters a picture to: the renderer SDK's `rendererLimits.filterIds`.
pub const RENDERER_FILTER_IDS: u64 = 20_000;
/// Most changes adopt draws per projection to measure what their pictures draw. Each is a render in a headless
/// browser, so past it a change is judged by its changed items, as when nothing can draw it.
pub const MAX_DRAWN_PER_PROJECTION: usize = 8;
/// The first renderer SDK release with which renderers say what they draw (the SDK's `drawnSinceSdk`): a renderer that
/// doesn't was most likely built with an earlier one, since a bundle doesn't record the SDK it was built with.
pub const DRAWN_SINCE_SDK: &str = "0.4.0";

/// The bound a picture exceeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// More steps than a renderer can declare ([`RENDERER_STEPS`]).
    Steps,
    /// More items than a host can filter ([`RENDERER_FILTER_IDS`]).
    Items,
    /// More changes than a readable picture draws ([`MAX_READABLE_CHANGES`]).
    Changes,
}

impl Bound {
    /// The bound as adopt's `skipped` names it (`reason`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Steps => "steps",
            Self::Items => "items",
            Self::Changes => "changes",
        }
    }
}

/// What is known of what a change's picture draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// Its renderer drew it and said what it draws.
    Drawn(Drawn),
    /// Its renderer drew it without saying what it draws, which breaks the renderer contract: most likely a renderer
    /// bundle built with an SDK before [`DRAWN_SINCE_SDK`], and the change is judged by its changed items.
    Unreported,
    /// It wasn't drawn: it didn't need to be ([`worth_drawing`]), past [`MAX_DRAWN_PER_PROJECTION`], or nothing could
    /// draw it.
    Unmeasured,
}

impl Measure {
    /// What the picture draws, when its renderer said.
    pub fn drawn(self) -> Option<Drawn> {
        match self {
            Self::Drawn(drawn) => Some(drawn),
            Self::Unreported | Self::Unmeasured => None,
        }
    }
}

/// Why a change's picture is too large to bookmark: the bound it exceeds and the message saying so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Illegible {
    pub bound: Bound,
    pub message: String,
}

/// A count a swept cell holds, 0 when it holds none.
fn count(cell: &Value, key: &str) -> u64 {
    cell[key].as_u64().unwrap_or(0)
}

/// Why no renderer can present a swept cell's picture, if none can: more steps than a renderer declares, or more
/// items than a host filters, from the sweep's comparison. Whatever a renderer folds, it is sent all of them.
fn beyond_renderers(cell: &Value) -> Option<Illegible> {
    let (steps, items) = (count(cell, "steps"), count(cell, "items"));
    if steps > RENDERER_STEPS {
        Some(Illegible {
            bound: Bound::Steps,
            message: format!("its picture has {steps} steps, more than the {RENDERER_STEPS} a renderer can declare"),
        })
    } else if items > RENDERER_FILTER_IDS {
        Some(Illegible {
            bound: Bound::Items,
            message: format!("its picture draws {items} items, more than the {RENDERER_FILTER_IDS} a host can filter"),
        })
    } else {
        None
    }
}

/// Whether drawing a swept cell's picture could change its verdict: its comparison changed more items than a readable
/// picture draws, which its renderer may fold into fewer, and no renderer limit already rules it out.
pub fn worth_drawing(cell: &Value) -> bool {
    beyond_renderers(cell).is_none() && count(cell, "changes") > MAX_READABLE_CHANGES
}

/// Why a swept cell's picture is too large to bookmark, if it is: past a renderer limit ([`beyond_renderers`]), or
/// drawing more than [`MAX_READABLE_CHANGES`] changes: those its renderer says it draws (`measure`), else, the
/// fallback, the items its comparison changed.
pub fn judge(cell: &Value, measure: Measure) -> Option<Illegible> {
    if let Some(beyond) = beyond_renderers(cell) {
        return Some(beyond);
    }
    let changed = count(cell, "changes");
    let message = match measure {
        Measure::Drawn(drawn) if drawn.changes > MAX_READABLE_CHANGES => format!(
            "its picture draws {} changes (of {changed} changed items), more than the {MAX_READABLE_CHANGES} a readable picture shows",
            drawn.changes
        ),
        Measure::Drawn(_) => return None,
        _ if changed <= MAX_READABLE_CHANGES => return None,
        Measure::Unreported => format!(
            "it changed {changed} items, more than the {MAX_READABLE_CHANGES} a readable picture shows, and its renderer breaks the renderer contract: it painted without saying what it draws (the message `drawn`), so a picture it may fold can't be judged. Most likely its bundle was built with a renderer SDK before {DRAWN_SINCE_SDK}, which didn't send it: rebuild it against the current SDK"
        ),
        Measure::Unmeasured => {
            format!("it changed {changed} items, more than the {MAX_READABLE_CHANGES} a readable picture shows")
        }
    };
    Some(Illegible {
        bound: Bound::Changes,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bookmark_limits_are_the_renderer_sdks() {
        let constants = include_str!("../../../renderers/sdk/src/constants.ts");
        let limit = |name: &str| {
            let line = constants
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("{name}: ")))
                .unwrap_or_else(|| panic!("rendererLimits.{name} is in the renderer SDK's constants.ts"));
            line.split(':')
                .nth(1)
                .unwrap()
                .trim()
                .trim_end_matches(',')
                .replace('_', "")
                .parse::<u64>()
                .unwrap()
        };
        assert_eq!(limit("steps"), RENDERER_STEPS);
        assert_eq!(limit("filterIds"), RENDERER_FILTER_IDS);
    }

    fn cell(changes: u64, steps: u64, items: u64) -> Value {
        json!({"changes": changes, "steps": steps, "items": items})
    }

    #[test]
    fn a_picture_is_judged_by_the_changes_it_draws_when_its_renderer_says() {
        // A lockfile update: hundreds of changed packages, drawn as a few cards that hold them.
        let lockfile = cell(MAX_READABLE_CHANGES * 2, 5, 3000);
        assert!(worth_drawing(&lockfile));
        let folded = Drawn { items: 60, changes: 12 };
        assert_eq!(judge(&lockfile, Measure::Drawn(folded)), None);
        let wall = Drawn {
            items: 900,
            changes: MAX_READABLE_CHANGES + 1,
        };
        let verdict = judge(&lockfile, Measure::Drawn(wall)).unwrap();
        assert_eq!(verdict.bound, Bound::Changes);
        assert_eq!(
            verdict.message,
            "its picture draws 201 changes (of 400 changed items), more than the 200 a readable picture shows"
        );
        // Exactly the limit is readable.
        let edge = Drawn {
            items: 900,
            changes: MAX_READABLE_CHANGES,
        };
        assert_eq!(judge(&lockfile, Measure::Drawn(edge)), None);
    }

    #[test]
    fn without_what_it_draws_a_picture_is_judged_by_its_changed_items() {
        let large = cell(MAX_READABLE_CHANGES + 1, 2, 400);
        assert_eq!(
            judge(&large, Measure::Unmeasured).unwrap().message,
            "it changed 201 items, more than the 200 a readable picture shows"
        );
        assert!(
            judge(&large, Measure::Unreported)
                .unwrap()
                .message
                .ends_with("it painted without saying what it draws (the message `drawn`), so a picture it may fold can't be judged. Most likely its bundle was built with a renderer SDK before 0.4.0, which didn't send it: rebuild it against the current SDK")
        );
        let small = cell(MAX_READABLE_CHANGES, 2, 400);
        assert!(!worth_drawing(&small));
        assert_eq!(judge(&small, Measure::Unmeasured), None);
        assert_eq!(judge(&small, Measure::Unreported), None);
    }

    #[test]
    fn what_a_picture_draws_never_lifts_a_renderer_limit() {
        let steps = cell(MAX_READABLE_CHANGES * 2, RENDERER_STEPS + 1, 400);
        let items = cell(MAX_READABLE_CHANGES * 2, 3, RENDERER_FILTER_IDS + 1);
        let small = Measure::Drawn(Drawn { items: 4, changes: 1 });
        for (cell, bound) in [(&steps, Bound::Steps), (&items, Bound::Items)] {
            // Drawing it changes nothing, so it isn't drawn.
            assert!(!worth_drawing(cell));
            assert_eq!(judge(cell, small).unwrap().bound, bound);
        }
    }
}
