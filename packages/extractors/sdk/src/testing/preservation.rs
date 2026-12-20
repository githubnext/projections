//! The extension conformance harness: an extension builds on a built-in rather than changing what it finds. It runs
//! the built-in and the extension on the same input and checks that the extension keeps every built-in item unchanged,
//! keeps its schema, draws the same extraction when run again, and draws a well-formed one.

use crate::contract::{DEFAULT_SCHEMA, messages};
use crate::say::{quoted, say};
use crate::{canonical_json, normalize_extraction};
use anyhow::{Result, bail};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What the harness found: both extractions, normalized, and the IDs of the items the extension adds, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Composition {
    pub built_in: Value,
    pub extraction: Value,
    pub added: Vec<String>,
}

/// Runs `built_in` and `extend` (twice), each a fresh extraction of the same input, and fails unless the extension
/// preserves the built-in: see the module. A built-in that documents an exception to exact preservation passes
/// `equivalent`, which [`compose`] leaves out.
pub fn compose_with(
    built_in: impl FnOnce() -> Result<Value>,
    mut extend: impl FnMut() -> Result<Value>,
    equivalent: impl Fn(&Value, &Value) -> bool,
) -> Result<Composition> {
    let (built_in, extended) = (built_in()?, extend()?);
    let schema = |document: &Value| document.get("schema").and_then(Value::as_str).unwrap_or(DEFAULT_SCHEMA).to_owned();
    if schema(&built_in) != schema(&extended) {
        bail!("{}", messages::EXTENSION_CHANGED_SCHEMA);
    }
    // The harness's own check first, so its shared message names an ambiguous previous ID, as in every SDK.
    identities(&built_in)?;
    identities(&extended)?;
    let built_in = normalize_extraction(&built_in)?;
    let extraction = normalize_extraction(&extended)?;
    if canonical_json(&normalize_extraction(&extend()?)?)? != canonical_json(&extraction)? {
        bail!("{}", messages::EXTENSION_NOT_DETERMINISTIC);
    }
    let mut existing = BTreeSet::new();
    for collection in ["entities", "relationships"] {
        let after: BTreeMap<&str, &Value> = items(&extraction, collection).map(|item| (id(item), item)).collect();
        for before in items(&built_in, collection) {
            existing.insert(id(before).to_owned());
            let Some(found) = after.get(id(before)) else {
                bail!("{}", say(messages::EXTENSION_LOST_ITEM, &[("id", id(before))]));
            };
            if canonical_json(before)? != canonical_json(found)? && !equivalent(before, found) {
                bail!("{}", say(messages::EXTENSION_CHANGED_ITEM, &[("id", id(before))]));
            }
        }
    }
    let added: BTreeSet<String> = ["entities", "relationships"]
        .into_iter()
        .flat_map(|collection| items(&extraction, collection))
        .map(|item| id(item).to_owned())
        .filter(|id| !existing.contains(id))
        .collect();
    let mut added: Vec<String> = added.into_iter().collect();
    // In UTF-16 code-unit order, as every SDK sorts IDs.
    added.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(Composition {
        built_in,
        extraction,
        added,
    })
}

/// Fails for a previous ID `document` can't mean: one of its current IDs, or one that both an entity and a relationship
/// claim. Items of one collection may claim one previous ID, a split.
fn identities(document: &Value) -> Result<()> {
    let current: BTreeSet<&str> = ["entities", "relationships"]
        .into_iter()
        .flat_map(|collection| items(document, collection))
        .map(id)
        .collect();
    let mut claims: BTreeMap<&str, &str> = BTreeMap::new();
    for collection in ["entities", "relationships"] {
        for item in items(document, collection) {
            for previous in item.get("previousIds").and_then(Value::as_array).into_iter().flatten() {
                let previous = previous.as_str().unwrap_or_default();
                let other = claims.insert(previous, collection).is_some_and(|claimed| claimed != collection);
                if current.contains(previous) || other {
                    bail!(
                        "{}",
                        say(
                            messages::EXTENSION_AMBIGUOUS_PREVIOUS_ID,
                            &[("id", &quoted(&Value::from(previous)))]
                        )
                    );
                }
            }
        }
    }
    Ok(())
}

/// [`compose_with`] holding the extension to exact preservation.
pub fn compose(built_in: impl FnOnce() -> Result<Value>, extend: impl FnMut() -> Result<Value>) -> Result<Composition> {
    compose_with(built_in, extend, |_, _| false)
}

fn items<'a>(extraction: &'a Value, collection: &str) -> impl Iterator<Item = &'a Value> {
    extraction[collection].as_array().into_iter().flatten()
}

fn id(item: &Value) -> &str {
    item["id"].as_str().unwrap_or_default()
}
