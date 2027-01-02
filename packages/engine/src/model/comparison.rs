use super::{Collection, Fields};
use crate::facts::Unrecorded;
use crate::volatility::Varied;
pub use projections_engine_verified::{Correspondence, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Remove,
    Restructure,
    Add,
}

impl StepKind {
    pub const ALL: [StepKind; 3] = [StepKind::Remove, StepKind::Restructure, StepKind::Add];

    pub fn name(self) -> &'static str {
        match self {
            StepKind::Remove => "remove",
            StepKind::Restructure => "restructure",
            StepKind::Add => "add",
        }
    }
}

/// How a comparison plays backwards: its steps mirrored, or its own
/// `reverseSteps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reverse {
    Mirror,
    Explicit,
}

/// One change a comparator claims. `varied` is empty exactly when the
/// change has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub id: String,
    pub collection: Collection,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub status: Status,
    pub correspondence: Correspondence,
    pub varied: Vec<Varied>,
    /// The facts only one side knows, each with a value other than its
    /// default there; empty when there are none.
    pub unrecorded: Vec<Unrecorded>,
    /// Whether those facts are the pair's only difference.
    pub unrecorded_only: bool,
    pub summary: Option<String>,
    /// The other items a person needs to read the change; none when it has
    /// none.
    pub context: Option<Context>,
}

/// A change's `context`: the IDs of the other items, in each revision, that
/// a person needs to read it (the containers of what changed, the entities a
/// changed relationship connects), in UTF-16 order, with the names of the
/// comparator rules that added to it. A removal's context is in `before`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Context {
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// The comparator `context` rules that added IDs, in the file's order;
    /// empty when the core's context is all of it.
    pub rules: Vec<String>,
}

impl Context {
    /// Whether it names no item.
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }

    /// One revision's IDs.
    pub fn side(&self, side: super::Side) -> &[String] {
        match side {
            super::Side::Before => &self.before,
            super::Side::After => &self.after,
        }
    }
}

impl Change {
    /// Whether the change is only expected variation: an exact pair whose
    /// every difference is within. Such changes are listed, so variation
    /// stays visible, but belong to no step.
    pub fn is_variation(&self) -> bool {
        crate::review::is_variation(self.status, self.correspondence, !self.varied.is_empty())
    }

    /// Whether the change is one a person reviews: its status, or its
    /// identity (a rename, split or merge), changed. Only these have context.
    pub fn is_scope_change(&self) -> bool {
        crate::review::is_reviewable(self.status, self.correspondence)
    }

    /// The change's own IDs on one side.
    pub fn side(&self, side: super::Side) -> &[String] {
        match side {
            super::Side::Before => &self.before,
            super::Side::After => &self.after,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub changes: Vec<String>,
    pub kind: Option<StepKind>,
    pub summary: Option<String>,
}

/// Changes a person reads as one: the same change to items of the same
/// kind, such as one middleware call added to 40 routes. A group is a count,
/// never an omission: each member is still a change of its own, in its step.
/// Its members, by change ID in UTF-16 order, share a collection and a status
/// and are never `unchanged`; `id` is unique among the comparison's groups
/// (by convention its first member's ID).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: String,
    pub changes: Vec<String>,
    /// What the members share, in words, when the comparator says.
    pub summary: Option<String>,
}

/// A comparison's `variation`: `within` counts the unchanged changes with
/// `varied`, `beyond` the modified changes with a difference beyond
/// tolerance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub within: usize,
    pub beyond: usize,
}

impl std::fmt::Display for Counts {
    /// As canonical JSON writes it.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{{\"beyond\":{},\"within\":{}}}", self.beyond, self.within)
    }
}

/// A comparison as a comparator writes it, before the Engine checks it.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub changes: Vec<Change>,
    pub steps: Vec<Step>,
    pub order: Option<Reverse>,
    pub reverse_steps: Option<Vec<Step>>,
    pub variation: Option<Counts>,
    /// Its groups of identical changes: none (`Some` of an empty list) when
    /// no changes group, absent (`None`) in a comparison written before
    /// groups.
    pub groups: Option<Vec<Group>>,
    pub metadata: Option<Fields>,
}

/// The `variation` summary of some changes; none when no change has
/// `varied`.
pub fn variation<'a>(changes: impl IntoIterator<Item = &'a Change>) -> Option<Counts> {
    let varied: Vec<&Change> = changes.into_iter().filter(|change| !change.varied.is_empty()).collect();
    if varied.is_empty() {
        return None;
    }
    Some(Counts {
        within: varied.iter().filter(|change| change.status == Status::Unchanged).count(),
        beyond: varied
            .iter()
            .filter(|change| change.status == Status::Modified && change.varied.iter().any(|varied| !varied.within))
            .count(),
    })
}
