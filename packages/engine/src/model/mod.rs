//! The typed model the Engine core works on. The parser (`crate::parse`)
//! builds it once from JSON, establishing every fact validation checks, and
//! encodes it back; nothing else reads or writes JSON.

mod comparison;
mod extraction;

pub use comparison::{Change, Comparison, Context, Correspondence, Counts, Group, Reverse, Status, Step, StepKind, variation};
pub use extraction::{Confidence, Entity, Evidence, Extraction, Item, ItemRef, LabelFormat, LabelPart, Link, Location, Node, Relationship};
pub use projections_engine_verified::datum::{Datum, Fields, Number};

/// The value at `keys` in an item's `data` (an RFC 6901 pointer's segments),
/// read through escaped reserved forms: a key the extractor wrote, such as
/// `exactNumber`, also finds the one-key object it became when escaped
/// (`~exactNumber`), so a volatile path, spread or basis written for the
/// document still resolves ("Reserved forms" in the extractions contract).
pub fn lookup<'a>(data: &'a Fields, keys: &[String]) -> Option<&'a Datum> {
    let (first, rest) = keys.split_first()?;
    rest.iter().try_fold(data.get(first)?, |value, key| {
        value.child(key).or_else(|| escaped_child(value, key))
    })
}

/// The value of a one-key object whose key is `key` escaped once, when `key`
/// is a reserved name after zero or more `~`.
fn escaped_child<'a>(value: &'a Datum, key: &str) -> Option<&'a Datum> {
    let fields = value.as_object().filter(|fields| fields.len() == 1)?;
    let (only, child) = fields.iter().next()?;
    let reserved = crate::parse::reserved::NAMES.contains(&key.trim_start_matches('~'));
    (reserved && only.strip_prefix('~') == Some(key)).then_some(child)
}

/// An extraction's two collections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Collection {
    Entities,
    Relationships,
}

impl Collection {
    /// Both, entities first.
    pub const ALL: [Collection; 2] = [Collection::Entities, Collection::Relationships];

    pub fn name(self) -> &'static str {
        match self {
            Collection::Entities => "entities",
            Collection::Relationships => "relationships",
        }
    }
}

/// Which extraction of a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Before,
    After,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Before => "before",
            Side::After => "after",
        }
    }
}
