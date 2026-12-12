//! Whether a swept change added or removed what a projection describes, or lacked it on both sides: a cell's
//! `presence`. Such a change isn't one in what the projection shows, so a sweep doesn't judge it
//! ([`super::signal::tally`]), count it as changed or rank it by its size.

use serde_json::{Value, json};

use super::{Change, signal::Tally};

/// What a change did to what the projection describes, when it isn't there throughout: `added`, `removed`, or
/// `absent` on both sides ([`projections_engine::presence_change`]: reported presence, or the legacy inference for an
/// extraction that omits it). None while it is present on both sides or a side's presence is unknown. Such a change
/// says nothing about how often the projection's subject changes, so a sweep doesn't judge it (`signal::tally`).
pub fn of(before: &Value, after: &Value) -> Option<&'static str> {
    use projections_engine::Transition;
    let change = projections_engine::presence_change(&before["extraction"], &after["extraction"])
        .ok()?
        .change;
    matches!(change, Transition::Added | Transition::Removed | Transition::Absent).then(|| change.name())
}

/// Whether one revision's extraction lacks what the projection describes: it reports it `absent`, or names missing
/// inputs and has no items ([`projections_engine::presence::read_side`]).
pub fn lacks(side: &Value) -> bool {
    projections_engine::presence::read_side(&side["extraction"], "")
        .is_ok_and(|side| side.presence == projections_engine::SidePresence::Absent)
}

/// Sets a cell's `presence` ([`of`]), when its change isn't one with what the projection describes on both sides.
pub fn mark(cell: &mut Value, before: &Value, after: &Value) {
    if let Some(presence) = of(before, after) {
        cell["presence"] = json!(presence);
    }
}

/// Whether a cell's change added or removed what the projection describes, or it is absent on both sides (its
/// `presence`): such a change isn't one in what it shows, so it isn't judged, counted as changed or ranked as large.
pub fn outside(cell: &Value) -> bool {
    cell["presence"].is_string()
}

/// Adds a ready row's `presence` field ([`json`]), when it has one.
pub fn annotate(row: &mut Value, tally: &Tally) {
    if let Some(presence) = json(tally) {
        row["presence"] = presence;
    }
}

/// The `presence` field of a ready row of `projections explore --sweep --json`: how many changes added or removed
/// what it describes, or lacked it on both sides; none when every change had it on both sides.
pub fn json(tally: &Tally) -> Option<Value> {
    (tally.outside() > 0).then(|| json!({"added": tally.added, "removed": tally.removed, "absent": tally.absent}))
}

/// The changes that added or removed what a projection describes, or lacked it on both sides ([`outside`]), in
/// words: `; added on #12; absent on 9`. Empty when every change had it on both sides.
pub(super) fn text(mine: &[&Value], changes: &[Change]) -> String {
    let on = |presence: &str| -> Vec<String> {
        changes
            .iter()
            .filter(|change| {
                mine.iter()
                    .any(|cell| cell["after"] == change.after.as_str() && cell["presence"] == presence)
            })
            .map(Change::label)
            .collect()
    };
    let mut text = String::new();
    for presence in ["added", "removed"] {
        let labels = on(presence);
        if !labels.is_empty() {
            text.push_str(&format!("; {presence} on {}", labels.join(", ")));
        }
    }
    let absent = on("absent").len();
    if absent > 0 {
        text.push_str(&format!(
            "; absent at both revisions of {absent} change{}",
            if absent == 1 { "" } else { "s" }
        ));
    }
    text
}
