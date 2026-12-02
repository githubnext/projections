//! Adopting a built-in extractor by name, though explore doesn't propose it
//! for this repository: `projections adopt repository-map`.

use super::{authored, candidate, candidates};
use crate::{collectors, runtime::Runner};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::Path;

/// The candidates `projections adopt` accepts for `ids`: explore's, plus,
/// for each of `ids` that names a built-in extractor explore doesn't propose
/// here (such as `repository-map`, which it never proposes), one from that
/// extractor's template.
pub fn adoptable(runner: &Runner, root: &Path, ids: &[String]) -> Result<Vec<Value>> {
    let mut candidates = candidates(runner, root)?;
    let named: Vec<&String> = ids
        .iter()
        .filter(|id| !candidates.iter().any(|candidate| candidate["id"] == id.as_str()))
        .collect();
    if named.is_empty() {
        return Ok(candidates);
    }
    let authored = authored(runner, root);
    for descriptor in collectors::catalog()["extractors"].as_array().into_iter().flatten() {
        let id = descriptor["id"].as_str().unwrap_or_default();
        if !named.iter().any(|named| *named == id) {
            continue;
        }
        let adopted = authored
            .iter()
            .find(|item| item["extractor"] == id || item["id"] == id)
            .and_then(|item| item["id"].as_str());
        let basis = json!({"named": true, "count": 0, "examples": []});
        candidates.push(candidate(descriptor, id, basis, adopted, descriptor["template"].clone()));
    }
    Ok(candidates)
}
