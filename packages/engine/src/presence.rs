//! Whether what a projection describes (its subject: a workflow, a manifest,
//! a schema file) exists at a revision, and what that makes of a pair of
//! extractions. An extraction reports it in `presence`: `present` or
//! `absent`. Omitted, it isn't reported, which is unknown, never present: an
//! omitted side is inferred absent when it names missing inputs and has no
//! items (the legacy reading, which v1 removes by requiring `presence`) and
//! inferred present when it has items, which an absent extraction can't. The
//! CLI, hosts and the kit read the pair's state from here (the `presence`
//! operation, `engine.presence`); `@githubnext/projections-schemas` mirrors it
//! for synchronous callers, and the shared conformance corpus holds both to it.

use crate::parse::{choice, object};
use crate::{Failure, fail, pointer};
use serde_json::{Value, json};

/// What an extraction reports of its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// It exists at the revision, though it may be empty.
    Present,
    /// It doesn't: the extraction has no items and names what is missing.
    Absent,
}

impl Presence {
    pub const ALL: [Presence; 2] = [Presence::Present, Presence::Absent];

    pub fn name(self) -> &'static str {
        match self {
            Presence::Present => "present",
            Presence::Absent => "absent",
        }
    }
}

/// What is known of one side's subject: reported or inferred, else unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePresence {
    Present,
    Absent,
    Unknown,
}

impl SidePresence {
    pub fn name(self) -> &'static str {
        match self {
            SidePresence::Present => "present",
            SidePresence::Absent => "absent",
            SidePresence::Unknown => "unknown",
        }
    }
}

/// What a pair's subject did between before and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    /// Absent before, present after: the change adds it.
    Added,
    /// Present before, absent after: the change removes it.
    Removed,
    /// Absent on both sides: there is nothing of it to compare.
    Absent,
    /// Present on both sides.
    Present,
    /// A side's presence is unknown.
    Unknown,
}

impl Transition {
    pub fn name(self) -> &'static str {
        match self {
            Transition::Added => "added",
            Transition::Removed => "removed",
            Transition::Absent => "absent",
            Transition::Present => "present",
            Transition::Unknown => "unknown",
        }
    }
}

/// One side's presence and whether it was inferred rather than reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side {
    pub presence: SidePresence,
    pub inferred: bool,
}

impl Side {
    pub fn to_json(&self) -> Value {
        json!({"presence": self.presence.name(), "inferred": self.inferred})
    }
}

/// The presence of a pair's subject on each side and what the change did to it.
/// `inferred` is true when either side's presence was inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceChange {
    pub before: SidePresence,
    pub after: SidePresence,
    pub change: Transition,
    pub inferred: bool,
}

impl PresenceChange {
    pub fn to_json(&self) -> Value {
        json!({"before": self.before.name(), "after": self.after.name(), "change": self.change.name(),
            "inferred": self.inferred})
    }
}

/// One side's presence from what it reports (`reported`), whether it names
/// missing inputs and whether it has items.
pub fn side(reported: Option<Presence>, missing_inputs: bool, items: bool) -> Side {
    let (presence, inferred) = match reported {
        Some(Presence::Present) => (SidePresence::Present, false),
        Some(Presence::Absent) => (SidePresence::Absent, false),
        None if items => (SidePresence::Present, true),
        None if missing_inputs => (SidePresence::Absent, true),
        None => (SidePresence::Unknown, false),
    };
    Side { presence, inferred }
}

/// What the change did to the subject, from each side's presence.
pub fn change(before: Side, after: Side) -> PresenceChange {
    use SidePresence::{Absent, Present, Unknown};
    let change = match (before.presence, after.presence) {
        (Absent, Present) => Transition::Added,
        (Present, Absent) => Transition::Removed,
        (Absent, Absent) => Transition::Absent,
        (Present, Present) => Transition::Present,
        (Unknown, _) | (_, Unknown) => Transition::Unknown,
    };
    PresenceChange {
        before: before.presence,
        after: after.presence,
        change,
        inferred: before.inferred || after.inferred,
    }
}

/// An extraction's `presence`: `present` or `absent`.
pub(crate) fn read(value: &Value, path: &str) -> Result<Presence, Failure> {
    choice(value, &Presence::ALL, Presence::name, path, "Expected present or absent")
        .map_err(|_| fail("invalid-presence", path, "Expected present or absent"))
}

/// Fails when an extraction reports its subject absent but has items, or names
/// nothing missing: absence is always of something nameable. `path` is the
/// extraction's.
pub(crate) fn check(presence: Option<Presence>, missing_inputs: bool, items: bool, path: &str) -> Result<(), Failure> {
    if presence != Some(Presence::Absent) {
        return Ok(());
    }
    let at = pointer(path, "presence");
    if items {
        return Err(fail(
            "absent-with-items",
            &at,
            "An absent extraction has no entities or relationships",
        ));
    }
    if !missing_inputs {
        return Err(fail(
            "absent-without-missing-input",
            &at,
            "An absent extraction names what is missing in missingInputs",
        ));
    }
    Ok(())
}

/// One side as `presence_change` reads it: only its `presence`, `missingInputs`,
/// `entities` and `relationships`, each optional, at `path`.
pub fn read_side(value: &Value, path: &str) -> Result<Side, Failure> {
    object(value, path)?;
    let reported = match value.get("presence") {
        None => None,
        Some(field) => Some(read(field, &pointer(path, "presence"))?),
    };
    let nonempty = |key: &str| match value.get(key) {
        None => Ok(false),
        Some(Value::Array(items)) => Ok(!items.is_empty()),
        Some(_) => Err(fail("invalid-type", &pointer(path, key), "Expected an array")),
    };
    let missing_inputs = nonempty("missingInputs")?;
    let (entities, relationships) = (nonempty("entities")?, nonempty("relationships")?);
    let items = entities || relationships;
    check(reported, missing_inputs, items, path)?;
    Ok(side(reported, missing_inputs, items))
}

/// The presence of a pair's subject: each side's, and what the change did to
/// it. It reads only what [`read_side`] does of each extraction, so a host can
/// send them trimmed.
pub fn presence_change(before: &Value, after: &Value) -> Result<PresenceChange, Failure> {
    Ok(change(read_side(before, "/before")?, read_side(after, "/after")?))
}
