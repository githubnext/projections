//! Groups of identical changes: which of a comparison's changes a person reads
//! as one, such as the same middleware call added to 40 routes. A group is a
//! count, never an omission: each member stays a change of its own, in its
//! step. The rule is structural, never by text similarity, and conservative:
//! similar isn't enough, only identical.
//!
//! - An entity's change groups with others of the same status, kind and
//!   container whose delta is the same: each field that changed (its own and
//!   each `data` field), with the same value before and after. An added or
//!   removed entity's delta is everything it holds, its label included, so
//!   only identical ones group. An entity that moved between containers is a
//!   change of its own.
//! - A relationship's change groups with others of the same status, kind and
//!   delta that share one end, the same item, while their other ends are
//!   items of one kind: the same middleware call added to 40 routes is one
//!   group, while a call to another middleware, or a timeout moved from
//!   another value, stays a change of its own. Where a change could join
//!   either way, the larger group takes it.
//!
//! Unchanged changes (expected variation among them), renames, splits and
//! merges never group, and neither does provenance (`evidence`,
//! `previousIds`) make two changes differ. Groups take [`MINIMUM`] or more
//! members, larger groups first, then by their shared change, each change in
//! at most one, so the same two extractions always give the same groups
//! whatever order the changes are listed in.
//!
//! The renderer kit's own rule (`identicalChangeGroups` in
//! `packages/renderers/kit/src/change-groups/rule.ts`), which it falls back to
//! for comparisons written before groups, is the same rule over its model.

use projections_engine::context::Containment;
use projections_engine::{Change, Collection, Correspondence, Extraction, Group, ItemRef, Side, Status, canonical, utf16_cmp};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};

/// The fewest identical changes that group: fewer read well as cards of their
/// own. The renderer kit's `identicalGroupMinimum`
/// (`packages/renderers/kit/src/constants.ts`) is the same number, for
/// comparisons written before groups; keep them equal.
pub const MINIMUM: usize = 4;

/// The groups of identical changes among `changes`, a comparison of `before`
/// and `after`: the default rule (see the module).
pub fn identical(before: &Extraction, after: &Extraction, changes: &[Change]) -> Vec<Group> {
    tightened(before, after, changes, |_| Ok::<_, std::convert::Infallible>(Some(Value::Null))).unwrap_or_else(|never| match never {})
}

/// The default rule, tightened: `tighten` says of each change that could
/// group whether it may (`None` keeps it apart) and a further key it shares
/// with the changes it groups with, on top of the default one. Every group is
/// one the default rule allows, so tightening never makes a group of changes
/// that aren't identical.
pub fn tightened<E>(
    before: &Extraction,
    after: &Extraction,
    changes: &[Change],
    mut tighten: impl FnMut(&Change) -> Result<Option<Value>, E>,
) -> Result<Vec<Group>, E> {
    let index = Index::new(before, after, changes);
    let mut ordered: Vec<&Change> = changes.iter().filter(|change| groupable(change)).collect();
    ordered.sort_by(|a, b| a.collection.cmp(&b.collection).then_with(|| utf16_cmp(&a.id, &b.id)));
    let mut buckets: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for change in ordered {
        let keys = index.keys(change);
        if keys.is_empty() {
            continue;
        }
        let Some(extra) = tighten(change)? else {
            continue;
        };
        for key in keys {
            let key = text(&json!([key, extra]));
            buckets.entry(key).or_default().push(&change.id);
        }
    }
    Ok(largest_first(&buckets, MINIMUM))
}

/// Whether a change can group: a change of its status (added, removed or
/// modified) to the same item on both sides, never a rename, split or merge.
fn groupable(change: &Change) -> bool {
    change.status != Status::Unchanged && matches!(change.correspondence, Correspondence::Exact | Correspondence::None)
}

/// A value as canonical JSON text, so two equal values always read the same.
fn text(value: &Value) -> String {
    canonical(value).expect("extracted values are canonical JSON")
}

/// Where an entity sits in the comparison, the same in both revisions: the
/// change that lists it, or an item no change lists, which is the same item
/// on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Row<'a> {
    Change(&'a str),
    Item(&'a str),
}

impl Row<'_> {
    fn key(self) -> Value {
        match self {
            Row::Change(id) => json!(["change", id]),
            Row::Item(id) => json!(["item", id]),
        }
    }
}

/// One side of the comparison, indexed: its items by ID, and each entity's
/// container (the first relationship, in the extraction's order, that
/// contains it).
struct Revision<'a> {
    items: HashMap<(Collection, &'a str), ItemRef<'a>>,
    parents: HashMap<&'a str, &'a str>,
    /// The one-to-one change that lists each entity, by its ID.
    rows: HashMap<&'a str, &'a str>,
}

impl<'a> Revision<'a> {
    fn new(extraction: &'a Extraction, changes: &'a [Change], side: Side) -> Self {
        let containment = Containment::of(extraction);
        let mut parents = HashMap::new();
        for relationship in extraction.relationships() {
            let (from, to) = (relationship.shape.from.as_str(), relationship.shape.to.as_str());
            if from != to && containment.contains(relationship) {
                parents.entry(to).or_insert(from);
            }
        }
        let items = Collection::ALL
            .into_iter()
            .flat_map(|collection| extraction.items(collection))
            .map(|item| ((item.collection, item.id), item))
            .collect();
        // Only a one-to-one change stands for its items: a split's parts, or a
        // merge's sources, are different items, with ends and containers of
        // their own.
        let rows = changes
            .iter()
            .filter(|change| change.collection == Collection::Entities && change.before.len() <= 1 && change.after.len() <= 1)
            .flat_map(|change| change.side(side).iter().map(|id| (id.as_str(), change.id.as_str())))
            .collect();
        Revision { items, parents, rows }
    }

    fn row(&self, entity: &'a str) -> Row<'a> {
        self.rows.get(entity).map_or(Row::Item(entity), |change| Row::Change(change))
    }
}

/// Both sides, indexed, and the kind of each entity row.
struct Index<'a> {
    sides: [(Side, Revision<'a>); 2],
    kinds: HashMap<Row<'a>, &'a str>,
}

impl<'a> Index<'a> {
    fn new(before: &'a Extraction, after: &'a Extraction, changes: &'a [Change]) -> Self {
        let sides = [
            (Side::Before, Revision::new(before, changes, Side::Before)),
            (Side::After, Revision::new(after, changes, Side::After)),
        ];
        let mut kinds = HashMap::new();
        // A row's kind is its after item's, or its before item's when it has none.
        for (side, extraction) in [(Side::Before, before), (Side::After, after)] {
            let revision = &sides[usize::from(side == Side::After)].1;
            for entity in extraction.entities() {
                kinds.insert(revision.row(&entity.id), entity.kind.as_str());
            }
        }
        Index { sides, kinds }
    }

    /// The item a change lists on each side that has one: one per side, as
    /// only exact and unmatched changes group.
    fn items(&self, change: &'a Change) -> Vec<(&Revision<'a>, ItemRef<'a>)> {
        self.sides
            .iter()
            .filter_map(|(side, revision)| {
                let id = change.side(*side).first()?;
                revision.items.get(&(change.collection, id.as_str())).map(|item| (revision, *item))
            })
            .collect()
    }

    /// The keys a groupable change shares with those it may group with: one
    /// for an entity, one for each end of a relationship; none when it can't
    /// group (an entity that moved, a relationship whose ends changed).
    fn keys(&self, change: &'a Change) -> Vec<Value> {
        let items = self.items(change);
        let Some((_, item)) = items.last() else {
            return Vec::new();
        };
        let shared = json!([change.collection.name(), change.status.name(), item.kind, delta(&items)]);
        match change.collection {
            Collection::Entities => match only(
                items
                    .iter()
                    .map(|(revision, item)| revision.parents.get(item.id).map(|parent| revision.row(parent))),
            ) {
                Some(parent) => vec![json!([shared, parent.map(Row::key)])],
                None => Vec::new(),
            },
            Collection::Relationships => {
                let ends = only(items.iter().map(|(revision, item)| {
                    let [from, to] = item.endpoints.expect("a relationship has endpoints");
                    (revision.row(from), revision.row(to))
                }));
                let Some((from, to)) = ends else {
                    return Vec::new();
                };
                let kind = |row: Row| self.kinds.get(&row).copied().unwrap_or_default();
                vec![
                    json!([shared, "to", to.key(), kind(from)]),
                    json!([shared, "from", from.key(), kind(to)]),
                ]
            }
        }
    }
}

/// The one value every item has, or none when they differ.
fn only<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

/// An item's fields as its change reads them, each as canonical JSON text:
/// its own fields and each `data` field by name (`data.<name>`), never its ID,
/// its ends or its provenance (`evidence`, `previousIds`).
fn fields(item: &ItemRef) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    fields.insert("kind".to_owned(), text(&json!(item.kind)));
    if let Some(label) = item.label {
        fields.insert("label".to_owned(), text(&json!(label)));
    }
    if let Some(confidence) = item.confidence {
        fields.insert("confidence".to_owned(), text(&json!(confidence.name())));
    }
    for (name, value) in item.data {
        let value = serde_json::to_value(value).expect("extracted values encode as JSON");
        fields.insert(format!("data.{name}"), text(&value));
    }
    fields
}

/// A change's delta: for an item both revisions have, each field that
/// differs, with its value before and after (absent as null, which no
/// field's text is); for one only one revision has, everything it holds.
/// Fields in UTF-16 order.
fn delta(items: &[(&Revision, ItemRef)]) -> Value {
    let mut entries: Vec<(String, Value)> = match items {
        [(_, was), (_, now)] => {
            let (was, now) = (fields(was), fields(now));
            let names: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
            names
                .into_iter()
                .filter(|name| was.get(*name) != now.get(*name))
                .map(|name| (name.clone(), json!([name, was.get(name), now.get(name)])))
                .collect()
        }
        [(_, item)] => fields(item)
            .into_iter()
            .map(|(name, value)| (name.clone(), json!([name, value])))
            .collect(),
        _ => Vec::new(),
    };
    entries.sort_by(|(a, _), (b, _)| utf16_cmp(a, b));
    Value::Array(entries.into_iter().map(|(_, entry)| entry).collect())
}

/// A bucket's place in the queue: its size when queued and its key.
#[derive(PartialEq, Eq)]
struct Queued<'k> {
    size: usize,
    key: &'k str,
}

impl Ord for Queued<'_> {
    /// Larger first, then by key in UTF-16 order: the greater comes first.
    fn cmp(&self, other: &Self) -> Ordering {
        self.size.cmp(&other.size).then_with(|| utf16_cmp(other.key, self.key))
    }
}

impl PartialOrd for Queued<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Groups from `buckets` of `minimum` or more, larger first, then by key, each
/// change in at most one. A bucket whose changes another group took is queued
/// again at the size it has left, so each is read again only when it shrinks.
fn largest_first(buckets: &BTreeMap<String, Vec<&str>>, minimum: usize) -> Vec<Group> {
    let mut taken: HashSet<&str> = HashSet::new();
    let mut groups = Vec::new();
    let mut queue: BinaryHeap<Queued> = buckets
        .iter()
        .filter(|(_, changes)| changes.len() >= minimum)
        .map(|(key, changes)| Queued { size: changes.len(), key })
        .collect();
    while let Some(next) = queue.pop() {
        let changes: Vec<&str> = buckets[next.key].iter().copied().filter(|id| !taken.contains(id)).collect();
        if changes.len() < next.size {
            if changes.len() >= minimum {
                queue.push(Queued {
                    size: changes.len(),
                    key: next.key,
                });
            }
            continue;
        }
        taken.extend(&changes);
        groups.push(Group {
            id: changes[0].to_owned(),
            changes: changes.into_iter().map(str::to_owned).collect(),
            summary: None,
        });
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::largest_first;
    use std::collections::BTreeMap;

    /// The groups `largest_first` makes of `buckets` with a minimum of two, each as its members.
    fn grouped(buckets: &[(&str, &[&'static str])]) -> Vec<Vec<String>> {
        let buckets: BTreeMap<String, Vec<&str>> = buckets.iter().map(|(key, changes)| ((*key).to_owned(), changes.to_vec())).collect();
        largest_first(&buckets, 2).into_iter().map(|group| group.changes).collect()
    }

    #[test]
    fn the_largest_bucket_groups_first_whatever_its_key() {
        assert_eq!(
            grouped(&[("a", &["1", "2"]), ("b", &["1", "2", "3", "4", "5"])]),
            [["1", "2", "3", "4", "5"]]
        );
    }

    #[test]
    fn equal_buckets_group_in_key_order() {
        assert_eq!(
            grouped(&[("b", &["1", "2", "3"]), ("a", &["3", "4", "5"])]),
            [vec!["3", "4", "5"], vec!["1", "2"]]
        );
    }

    #[test]
    fn a_bucket_that_lost_members_waits_its_turn_at_its_new_size() {
        // `a` takes 1 to 6; `b` keeps 7 and 8, so `c`, now larger, groups before it, and `b` is left with nothing;
        // `d` keeps 11, 12 and 13 and still groups.
        let found = grouped(&[
            ("a", &["1", "2", "3", "4", "5", "6"]),
            ("b", &["1", "2", "3", "7", "8"]),
            ("c", &["7", "8", "9", "10"]),
            ("d", &["4", "11", "12", "13"]),
        ]);
        assert_eq!(
            found,
            [
                vec!["1", "2", "3", "4", "5", "6"],
                vec!["7", "8", "9", "10"],
                vec!["11", "12", "13"]
            ]
        );
    }
}
