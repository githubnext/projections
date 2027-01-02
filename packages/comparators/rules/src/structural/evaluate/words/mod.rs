//! The generated messages' words (decision 0222): each message's ID in the rules comparator's catalog,
//! `messages/en.json`, and its English, formatted from that catalog.

use projections_engine::message_catalog;
use projections_engine::messages::{Catalog, Message};
use serde_json::Value;
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

/// The rules comparator's English catalog: MessageFormat 2 sources by message ID.
pub(super) const CATALOG: &str = include_str!("../../../../messages/en.json");

/// An entity related to itself (`no-cycles`).
pub(super) const SELF_RELATION: &str = "rules.self-relation";
/// Entities that form a cycle (`no-cycles`).
pub(super) const CYCLE: &str = "rules.cycle";
/// A relationship a `never` rule forbids (`reach: direct`).
pub(super) const RELATION_FORBIDDEN: &str = "rules.relation-forbidden";
/// A path a `never` rule forbids (`reach: transitive`).
pub(super) const REACH_FORBIDDEN: &str = "rules.reach-forbidden";
/// A relationship no `allow` entry of an `only` rule permits.
pub(super) const RELATION_NOT_ALLOWED: &str = "rules.relation-not-allowed";
/// An entity with no row in a lookup's table (`missing: violation`).
pub(super) const ROW_MISSING: &str = "rules.row-missing";
/// A value a `values` rule's `none-of` lists.
pub(super) const VALUE_FORBIDDEN: &str = "rules.value-forbidden";
/// A value outside a `values` rule's `subset-of`.
pub(super) const VALUE_OUTSIDE: &str = "rules.value-outside";
/// The values a `same-value` rule found.
pub(super) const VALUES_DIFFER: &str = "rules.values-differ";

/// Every ID a generated message has.
#[cfg(test)]
const IDS: [&str; 9] = [
    SELF_RELATION,
    CYCLE,
    RELATION_FORBIDDEN,
    REACH_FORBIDDEN,
    RELATION_NOT_ALLOWED,
    ROW_MISSING,
    VALUE_FORBIDDEN,
    VALUE_OUTSIDE,
    VALUES_DIFFER,
];

fn catalog() -> Result<&'static Catalog, String> {
    static PARSED: OnceLock<Result<Catalog, String>> = OnceLock::new();
    PARSED.get_or_init(|| message_catalog(CATALOG)).as_ref().map_err(Clone::clone)
}

/// `message` in English.
pub(super) fn english(message: &Message) -> Result<String, String> {
    catalog()?.format(message)
}

/// A value as a message's argument says it: a string as itself, anything else as its JSON.
pub(super) fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
