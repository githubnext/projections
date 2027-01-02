//! How a graph context's methods find what they name at once, over a graph as large as a repository's files: an index of
//! the entities' IDs, the relationships' IDs, and what each entity contains or owns, each made the first time a method
//! needs it and kept up to date as the stage adds to the graph. An entity a stage removes, with what it contains, is
//! marked removed, which every method skips, and the graph is compacted once ([`Lookup::compact`]): before a method that
//! reads or adds to all of it, and when the stage ends.

use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

/// What a graph context finds what its methods name with, over one stage's run: give its host `&Lookup::default()`.
#[derive(Default)]
pub struct Lookup(RefCell<State>);

/// What [`Lookup`] keeps.
#[derive(Default)]
struct State {
    /// Where each entity is, by its ID (the first one, as a search in order finds it).
    entities: Option<HashMap<String, usize>>,
    /// The relationships' IDs.
    relationships: Option<HashSet<String>>,
    /// The entities each entity contains or owns, by its ID.
    owned: Option<HashMap<String, Vec<String>>>,
    /// The entities removed and not yet compacted away.
    removed: HashSet<String>,
}

impl Lookup {
    /// Where the entity `id` is in `entities`, unless it's removed.
    pub(super) fn entity(&self, entities: &[Json], id: &str) -> Option<usize> {
        let mut state = self.0.borrow_mut();
        if state.removed.contains(id) {
            return None;
        }
        let index = state.entities.get_or_insert_with(|| {
            let mut index = HashMap::with_capacity(entities.len());
            for (at, entity) in entities.iter().enumerate() {
                if let Some(id) = entity["id"].as_str() {
                    index.entry(id.to_owned()).or_insert(at);
                }
            }
            index
        });
        index.get(id).copied()
    }

    /// Whether a relationship of `relationships` has the ID `id`.
    pub(super) fn relationship(&self, relationships: &[Json], id: &str) -> bool {
        let mut state = self.0.borrow_mut();
        let ids = state
            .relationships
            .get_or_insert_with(|| relationships.iter().filter_map(|r| r["id"].as_str().map(str::to_owned)).collect());
        ids.contains(id)
    }

    /// That the entity `id` was added at `at`.
    pub(super) fn added(&self, id: &str, at: usize) {
        if let Some(index) = &mut self.0.borrow_mut().entities {
            index.entry(id.to_owned()).or_insert(at);
        }
    }

    /// That `relationship` was added; `owning` says whether its kind is one whose target goes with its source.
    pub(super) fn related(&self, relationship: &Json, owning: impl Fn(&str) -> bool) {
        let mut state = self.0.borrow_mut();
        if let (Some(ids), Some(id)) = (&mut state.relationships, relationship["id"].as_str()) {
            ids.insert(id.to_owned());
        }
        if let (Some(owned), Some(from), Some(to)) = (&mut state.owned, relationship["from"].as_str(), relationship["to"].as_str())
            && relationship["kind"].as_str().is_some_and(&owning)
        {
            owned.entry(from.to_owned()).or_default().push(to.to_owned());
        }
    }

    /// Marks the entity `id` removed, with what it contains or owns at any depth: the targets of `relationships` of a
    /// kind `owning` says goes with its source.
    pub(super) fn remove(&self, relationships: &[Json], id: &str, owning: impl Fn(&str) -> bool) {
        let state = &mut *self.0.borrow_mut();
        let owned = state.owned.get_or_insert_with(|| {
            let mut owned: HashMap<String, Vec<String>> = HashMap::new();
            for r in relationships.iter().filter(|r| r["kind"].as_str().is_some_and(&owning)) {
                if let (Some(from), Some(to)) = (r["from"].as_str(), r["to"].as_str()) {
                    owned.entry(from.to_owned()).or_default().push(to.to_owned());
                }
            }
            owned
        });
        let mut pending = vec![id.to_owned()];
        while let Some(id) = pending.pop() {
            if state.removed.insert(id.clone()) {
                pending.extend(owned.get(&id).into_iter().flatten().cloned());
            }
        }
    }

    /// Takes the removed entities out of `entities`, with every relationship to or from them, and forgets where
    /// everything was. Returns the IDs removed, when any were.
    pub(super) fn compact(&self, entities: &mut Vec<Json>, relationships: &mut Vec<Json>) -> Option<BTreeSet<String>> {
        let mut state = self.0.borrow_mut();
        if state.removed.is_empty() {
            return None;
        }
        let removed = std::mem::take(&mut state.removed);
        let gone = |item: &Json, end: &str| item[end].as_str().is_some_and(|id| removed.contains(id));
        entities.retain(|entity| !gone(entity, "id"));
        relationships.retain(|r| !gone(r, "from") && !gone(r, "to"));
        *state = State::default();
        Some(removed.into_iter().collect())
    }
}
