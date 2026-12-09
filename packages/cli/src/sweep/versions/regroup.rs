//! Tallied list entries whose versions moved, regrouped so a bump that unifies or splits them only moves versions: see
//! [`regrouped`].

use super::Versions;
use serde_json::Value;

/// The attribute an entry of a list tallies with: how many of the same thing the entry stands for, as each of
/// github-actions-jobs' `steps.actions` counts the steps that use one action at one ref. See [`regrouped`].
const TALLY_ATTRIBUTE: &str = "count";
/// A modified item's two sides with the tallied entries whose versions moved regrouped: in each list, at any depth,
/// entries of the same [`group`] whose versions moved between the sides are merged on both, into the first of them
/// with their tallies added up.
///
/// An extractor that tallies keeps one entry for each version, as github-actions-jobs keeps one for each action and
/// ref, so a bump that unifies an action's refs (`actions/cache` at `v5` once and `v6` once, to `v6` twice) or splits
/// them changes how many entries there are, not only their versions. Regrouped, both sides have one entry for the
/// action, used twice, and only its versions moved. A group whose entries are the same on both sides isn't
/// regrouped, so its entries keep their places, and moving them is still a change; so is a use added or dropped,
/// which changes the group's tally.
pub(super) fn regrouped(versions: &Versions, old: &Value, new: &Value) -> (Value, Value) {
    let (mut old, mut new) = (old.clone(), new.clone());
    if let (Some(before), Some(after)) = (old.get_mut("data"), new.get_mut("data")) {
        regroup(versions, before, after);
    }
    (old, new)
}

/// [`regrouped`]'s walk over the two sides of an item's data, in step.
fn regroup(versions: &Versions, before: &mut Value, after: &mut Value) {
    match (before, after) {
        (Value::Object(before), Value::Object(after)) => {
            for (key, value) in before.iter_mut() {
                if let Some(other) = after.get_mut(key) {
                    regroup(versions, value, other);
                }
            }
        }
        (Value::Array(before), Value::Array(after)) => {
            for (value, other) in before.iter_mut().zip(after.iter_mut()) {
                regroup(versions, value, other);
            }
            let moved = moved_groups(versions, before, after);
            merge(versions, before, &moved);
            merge(versions, after, &moved);
        }
        _ => {}
    }
}

/// What a list entry is the same thing as, whatever its versions: the entry without its [`TALLY_ATTRIBUTE`] and with
/// its versions masked. Only for an entry that tallies, with a whole-number tally, and has a version attribute of its
/// own (as a step's `ref`), so an entry that only counts something, as a matrix's values might, is never one.
fn group(versions: &Versions, entry: &Value) -> Option<Value> {
    let fields = entry.as_object()?;
    tally(entry)?;
    if !fields.keys().any(|key| versions.attributes.contains(&key.as_str())) {
        return None;
    }
    let mut group = untallied(entry);
    versions.mask_attributes(&mut group);
    Some(group)
}

/// The [`group`]s whose entries differ between two sides of a list, in their versions or tallies.
fn moved_groups(versions: &Versions, before: &[Value], after: &[Value]) -> Vec<Value> {
    let mut groups: Vec<Value> = vec![];
    for entry in before.iter().chain(after) {
        if let Some(group) = group(versions, entry).filter(|group| !groups.contains(group)) {
            groups.push(group);
        }
    }
    groups.retain(|group| members(versions, before, group) != members(versions, after, group));
    groups
}

/// A list's entries of one [`group`], in a stable order, so two sides compare as sets.
fn members(versions: &Versions, list: &[Value], group: &Value) -> Vec<String> {
    let mut members: Vec<String> = list
        .iter()
        .filter(|entry| self::group(versions, entry).as_ref() == Some(group))
        .map(Value::to_string)
        .collect();
    members.sort();
    members
}

/// Merges a list's entries of each of the `moved` [`group`]s into the first of them, adding up their tallies.
fn merge(versions: &Versions, list: &mut Vec<Value>, moved: &[Value]) {
    let mut merged: Vec<(Option<Value>, Value)> = Vec::with_capacity(list.len());
    for entry in list.drain(..) {
        let group = group(versions, &entry).filter(|group| moved.contains(group));
        let first = group
            .as_ref()
            .and_then(|group| merged.iter_mut().find(|(kept, _)| kept.as_ref() == Some(group)));
        match first {
            Some((_, kept)) => {
                let total = tally(kept).unwrap_or_default() + tally(&entry).unwrap_or_default();
                kept[TALLY_ATTRIBUTE] = Value::from(total);
            }
            None => merged.push((group, entry)),
        }
    }
    list.extend(merged.into_iter().map(|(_, entry)| entry));
}

/// A list entry's [`TALLY_ATTRIBUTE`], if it has a whole-number one.
fn tally(entry: &Value) -> Option<u64> {
    entry.get(TALLY_ATTRIBUTE)?.as_u64()
}

/// A tallied list entry without its [`TALLY_ATTRIBUTE`].
fn untallied(entry: &Value) -> Value {
    let mut entry = entry.clone();
    if let Some(fields) = entry.as_object_mut() {
        fields.remove(TALLY_ATTRIBUTE);
    }
    entry
}
