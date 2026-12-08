//! How many changes a comparison makes, as a person reading its picture counts
//! them: its entities' changes and its relationships' changes, apart, by
//! status.
//!
//! Containment isn't a change of its own ([`held_by_entity`]). A relationship
//! that places one entity inside another ([`Containment`]) is how that entity
//! is held, so its change is counted with the entity it places: not at all
//! when that entity changed too (adding a declaration adds the `contains`
//! relationship from its package with it, one change), and as that entity
//! `modified` when it didn't (it moved to another container). Every other
//! relationship's change counts as a relationship's.
//!
//! The CLI's sweep cells report these counts, so a sweep says `13 added` where
//! the picture draws 13 new declarations, not 25 for the declarations and the
//! relationships that hold them.

use crate::context::Containment;
use crate::model::{Collection, Extraction, Relationship, Status};
use crate::review::is_content_change;
use std::collections::{BTreeMap, HashMap};

/// A comparison's changes, counted by collection and status (`added`,
/// `removed`, `modified`, `unchanged`), each status a collection has none of
/// left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    pub entities: BTreeMap<&'static str, usize>,
    pub relationships: BTreeMap<&'static str, usize>,
}

impl ChangeCounts {
    /// Every change counted, of both collections.
    pub fn total(&self) -> usize {
        self.entities.values().chain(self.relationships.values()).sum()
    }

    fn count(counts: &mut BTreeMap<&'static str, usize>, status: Status) {
        *counts.entry(status.name()).or_insert(0) += 1;
    }
}

/// What counting reads of one change: its collection, its status and the
/// IDs it names on each side ([`crate::count_changes`] reads them from a
/// comparison's JSON).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountedChange {
    pub collection: Collection,
    pub status: Status,
    pub before: Vec<String>,
    pub after: Vec<String>,
}

/// The entity a containment relationship's change holds, and the status that
/// change gives it when the entity has no change of its own: `modified` for a
/// content change (it moved, or how it is held changed), `unchanged` for a
/// change that is only expected variation. `None` when the change isn't only
/// containment: one of the relationships it names, on its side, doesn't place
/// an entity inside another.
pub fn held_by_entity<'a>(relationships: &[(&'a str, bool)], status: Status) -> Option<(Vec<&'a str>, Status)> {
    if relationships.is_empty() || relationships.iter().any(|(_, contains)| !contains) {
        return None;
    }
    let held = if is_content_change(status) {
        Status::Modified
    } else {
        Status::Unchanged
    };
    Some((relationships.iter().map(|(to, _)| *to).collect(), held))
}

/// One side's relationships, by ID, and which of them place one entity
/// inside another.
struct Placement<'a> {
    containment: Containment<'a>,
    relationships: HashMap<&'a str, &'a Relationship>,
}

impl<'a> Placement<'a> {
    fn of(extraction: &'a Extraction) -> Self {
        Placement {
            containment: Containment::of(extraction),
            relationships: extraction
                .relationships()
                .iter()
                .map(|relationship| (relationship.id.as_str(), relationship))
                .collect(),
        }
    }

    /// The relationship's contained entity and whether it is containment; an
    /// ID the extraction has no relationship for isn't containment.
    fn of_id(&self, id: &str) -> (&'a str, bool) {
        self.relationships.get(id).map_or(("", false), |relationship| {
            (relationship.shape.to.as_str(), self.containment.contains(relationship))
        })
    }
}

/// A comparison's changes counted ([`ChangeCounts`]), its relationships read
/// in `before` and `after`, the extractions it compares. An entity that
/// containment held counts once: as its own change, promoted from `unchanged`
/// (only expected variation) to `modified` when it also moved, else as the
/// status its containment gives it.
pub fn change_counts(before: &Extraction, after: &Extraction, changes: &[CountedChange]) -> ChangeCounts {
    let (earlier, later) = (Placement::of(before), Placement::of(after));
    let mut counts = ChangeCounts::default();
    // Each entity change's status, and the change each entity it names belongs to.
    let mut entity_statuses: Vec<Status> = Vec::new();
    let mut entity_change: HashMap<&str, usize> = HashMap::new();
    let mut held: Vec<(Vec<&str>, Status)> = Vec::new();
    for change in changes {
        match change.collection {
            Collection::Entities => {
                for id in change.before.iter().chain(&change.after) {
                    entity_change.insert(id, entity_statuses.len());
                }
                entity_statuses.push(change.status);
            }
            Collection::Relationships => {
                let relationships: Vec<(&str, bool)> = change
                    .before
                    .iter()
                    .map(|id| earlier.of_id(id))
                    .chain(change.after.iter().map(|id| later.of_id(id)))
                    .collect();
                match held_by_entity(&relationships, change.status) {
                    Some(entities) => held.push(entities),
                    None => ChangeCounts::count(&mut counts.relationships, change.status),
                }
            }
        }
    }
    let mut moved: BTreeMap<&str, Status> = BTreeMap::new();
    for (entities, status) in held {
        for entity in entities {
            let counted = match entity_change.get(entity) {
                Some(&index) => &mut entity_statuses[index],
                None => moved.entry(entity).or_insert(status),
            };
            *counted = held_status(*counted, status);
        }
    }
    for status in entity_statuses.into_iter().chain(moved.into_values()) {
        ChangeCounts::count(&mut counts.entities, status);
    }
    counts
}

/// An entity's status once containment that holds it changed too: a move
/// (`modified` containment) makes an entity that only varied within tolerance
/// (`unchanged`) `modified`; an addition, removal or modification of its own
/// says more than the move and stays.
pub fn held_status(own: Status, containment: Status) -> Status {
    if own == Status::Unchanged && containment == Status::Modified {
        Status::Modified
    } else {
        own
    }
}
