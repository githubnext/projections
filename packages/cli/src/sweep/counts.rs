//! What a sweep cell counts: its comparison's changes as a person reading the
//! picture counts them ([`projections_engine::change_counts`]), entities and
//! relationships apart, a containment relationship counted with the entity it
//! holds rather than as a change of its own. A cell's `changes` is their total
//! and its `counts` the two collections by status:
//! `{"entities": {"added": 13}, "relationships": {"added": 2}}`. The sweep's
//! text, its JSON and adopt's choice of bookmarks all read these, so they
//! agree with each other and with the picture.

use anyhow::Result;
use projections_engine::{ChangeCounts, Extraction};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A comparison document's changes counted, its relationships read in the
/// extractions it compares.
pub(super) fn counted(comparison: &Value) -> Result<ChangeCounts> {
    let failed = |failure: projections_engine::Failure| {
        anyhow::anyhow!(
            "The comparison's changes can't be counted: {}",
            failure.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
        )
    };
    let side = |side: &str| Extraction::from_json(&comparison[side]["extraction"], &format!("/{side}/extraction")).map_err(failed);
    projections_engine::count_changes(&side("before")?, &side("after")?, &comparison["comparison"]).map_err(failed)
}

/// A cell's `counts`: `{"entities": {"added": 13}, "relationships": {}}`.
pub(super) fn json(counts: &ChangeCounts) -> Value {
    let collection = |counts: &BTreeMap<&str, usize>| {
        Value::Object(
            counts
                .iter()
                .map(|(status, count)| ((*status).to_owned(), json!(count)))
                .collect::<Map<_, _>>(),
        )
    };
    json!({"entities": collection(&counts.entities), "relationships": collection(&counts.relationships)})
}

/// A cell's `counts` in words: its entities' changes by status, then its
/// relationships' (`12 added, 1 modified, 2 relationships added`); `no changes`
/// when it counts none.
pub fn text(counts: &Value) -> String {
    let statuses = |collection: &str| -> Vec<(String, u64)> {
        counts[collection]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(status, count)| Some((status.clone(), count.as_u64().filter(|count| *count > 0)?)))
            .collect()
    };
    let entities = statuses("entities").into_iter().map(|(status, count)| format!("{count} {status}"));
    let relationships = statuses("relationships")
        .into_iter()
        .map(|(status, count)| format!("{count} {} {status}", if count == 1 { "relationship" } else { "relationships" }));
    let parts: Vec<String> = entities.chain(relationships).collect();
    if parts.is_empty() {
        "no changes".to_owned()
    } else {
        parts.join(", ")
    }
}
