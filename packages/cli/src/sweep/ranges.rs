//! Which sweep's range `adopt` uses for a projection: the ranges of the sweeps that concluded, each projection in the
//! newest one that sampled it ([`super::range`] keeps them).

use super::Range;
use serde_json::{Value, json};

/// The ranges of the sweeps that concluded, newest first, each holding only the projections no newer one sampled: so
/// each projection is in the range it was last swept across. A range that sampled no projection in particular (a
/// `serve` sweep's, or one an older version recorded) covers every projection, and so replaces every older one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranges(pub Vec<Range>);

impl Range {
    /// Whether this range sampled `id` of `project`: it did when it sampled no projection in particular of it.
    fn covers(&self, project: &str, id: &str) -> bool {
        self.project == project && (self.samples.is_empty() || self.samples.contains_key(id))
    }
}

impl Ranges {
    /// These ranges with `newer`, a sweep that just concluded, first: each older one of the same project gives up the
    /// projections `newer` sampled, and is dropped once it has none left; another project's are left as they are.
    pub fn with(self, newer: Range) -> Self {
        let older: Vec<Range> = self
            .0
            .into_iter()
            .filter_map(|mut older| {
                if older.project != newer.project {
                    return Some(older);
                }
                if newer.samples.is_empty() {
                    return None;
                }
                let covers_all = older.samples.is_empty();
                older.samples.retain(|id, _| !newer.samples.contains_key(id));
                (covers_all || !older.samples.is_empty()).then_some(older)
            })
            .collect();
        Self(std::iter::once(newer).chain(older).collect())
    }

    /// The range `adopt` looks for bookmarks of `project`'s `ids` in: the newest of that project that sampled every
    /// one of them, else the newest that sampled any, whose window the rest are sampled from too. None when no
    /// concluded sweep of the project sampled any of them.
    pub fn applying(&self, project: &str, ids: &[String]) -> Option<&Range> {
        self.0
            .iter()
            .find(|range| ids.iter().all(|id| range.covers(project, id)))
            .or_else(|| self.0.iter().find(|range| ids.iter().any(|id| range.covers(project, id))))
    }

    pub(super) fn json(&self) -> Value {
        json!({"sweeps": self.0.iter().map(Range::json).collect::<Vec<_>>()})
    }

    /// The ranges recorded in `value`: a list, or the single range an older version recorded.
    pub(super) fn from_json(value: &Value) -> Self {
        match value["sweeps"].as_array() {
            Some(sweeps) => Self(sweeps.iter().filter_map(Range::from_json).collect()),
            None => Self(Range::from_json(value).into_iter().collect()),
        }
    }
}
