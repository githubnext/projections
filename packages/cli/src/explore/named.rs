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
        let template = descriptor["template"].clone();
        // An extractor that reads one file or project is adopted only for the one its template names, as explore's
        // per-file, .NET and TypeScript proposals match.
        let wanted = target(id, &template["inputs"]);
        let adopted = authored
            .iter()
            .find(|item| item["id"] == id || (item["extractor"] == id && target(id, &item["inputs"]) == wanted))
            .and_then(|item| item["id"].as_str());
        let basis = json!({"named": true, "count": 0, "examples": []});
        candidates.push(candidate(descriptor, id, basis, adopted, template));
    }
    Ok(candidates)
}

/// What a definition of the built-in extractor `id` with `inputs` reads, when it reads one file or project: its
/// workflow, its .NET project, or its TypeScript configuration (the root `tsconfig.json` when unset). `None` for an
/// extractor that reads the whole project.
fn target(id: &str, inputs: &Value) -> Option<Value> {
    if id == super::typescript::EXTRACTOR {
        return Some(inputs.get("tsconfig").cloned().unwrap_or_else(|| json!("tsconfig.json")));
    }
    let input = collectors::per_file_input(id)
        .or_else(|| matches!(id, "dotnet-public-api" | "dotnet-di" | "efcore-schema").then_some("project"))?;
    Some(inputs.get(input).cloned().unwrap_or(Value::Null))
}
