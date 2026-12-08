//! Whether a change's picture is legible enough to bookmark: the policy adopt
//! applies to every change it considers. A bookmark is a picture someone reads
//! change by change, so adopt passes over a change whose picture a renderer
//! can't present (more steps or items than the renderer SDK's limits) or that
//! is too large to read.

use serde_json::Value;

/// Most items one change may change and still be bookmarked. A bookmark is a
/// picture someone reads change by change; past a couple of hundred changed
/// items (a regenerated lockfile, a deleted directory, a moved package) it is a
/// wall of colour, and the renderers' own limits are far higher.
pub const MAX_CHANGED_ITEMS: u64 = 200;
/// Most step boundaries a renderer may declare: the renderer SDK's `rendererLimits.steps`.
pub const RENDERER_STEPS: u64 = 1000;
/// Most item IDs a host filters a picture to: the renderer SDK's `rendererLimits.filterIds`.
pub const RENDERER_FILTER_IDS: u64 = 20_000;

/// The bound a picture exceeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// More steps than a renderer can declare ([`RENDERER_STEPS`]).
    Steps,
    /// More items than a host can filter ([`RENDERER_FILTER_IDS`]).
    Items,
    /// More changes than a readable picture shows ([`MAX_CHANGED_ITEMS`]).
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

/// Why a swept cell's picture is too large to bookmark, if it is: its changed items, steps (each a renderer declares)
/// and drawn items (each a host may filter to), from the sweep's comparison.
pub fn judge(cell: &Value) -> Option<Illegible> {
    let (changes, steps, items) = (count(cell, "changes"), count(cell, "steps"), count(cell, "items"));
    let (bound, message) = if steps > RENDERER_STEPS {
        (
            Bound::Steps,
            format!("its picture has {steps} steps, more than the {RENDERER_STEPS} a renderer can declare"),
        )
    } else if items > RENDERER_FILTER_IDS {
        (
            Bound::Items,
            format!("its picture draws {items} items, more than the {RENDERER_FILTER_IDS} a host can filter"),
        )
    } else if changes > MAX_CHANGED_ITEMS {
        (
            Bound::Changes,
            format!("it changed {changes} items, more than the {MAX_CHANGED_ITEMS} a readable picture shows"),
        )
    } else {
        return None;
    };
    Some(Illegible { bound, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_limits_are_the_renderer_sdks() {
        let frame = include_str!("../../../renderers/sdk/src/protocol/frame.ts");
        let limit = |name: &str| {
            let line = frame
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("{name}: ")))
                .unwrap_or_else(|| panic!("rendererLimits.{name} is in frame.ts"));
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
}
