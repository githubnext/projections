//! An extraction's fluency ([fluency](https://github.com/githubnext/projections/blob/main/docs/contracts/fluency.md)):
//! the level it states for each schema and vocabulary it follows that has facts, and the facts of those levels its
//! stages didn't record, from the fact table every SDK shares ([`FACTS`]).

use crate::contract::{FACTS, Fact, messages};
use crate::say::say;
use anyhow::{Result, bail};
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A fact's path: its keys under `data`, passing through lists of values, such as `["contract", "sealed"]`.
pub type FactPath = Vec<String>;

/// What an extraction states of its fluency: its `fluency` and `unrecorded` fields, each left out when it has none.
/// Set them on a [`schema::Extraction`](crate::schema::Extraction), whose fields have the same types, or serialize it
/// into an extraction's JSON object.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Fluency {
    /// The level it writes for each schema and vocabulary it follows that has facts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fluency: Option<BTreeMap<String, i64>>,
    /// The facts of those levels that no stage recorded, in order of path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unrecorded: Option<Vec<FactPath>>,
}

/// Whether `fact` is at `path`.
fn at(fact: &Fact, path: &[String]) -> bool {
    fact.path.len() == path.len() && fact.path.iter().zip(path).all(|(key, other)| key == other)
}

/// Orders paths key by key, by UTF-16 code units, as the Engine does: a shorter prefix first.
fn by_path(a: &FactPath, b: &FactPath) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(left, right)| left.encode_utf16().cmp(right.encode_utf16()))
        .find(|order| order.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// The `fluency` and `unrecorded` an extraction of `schema`, following `vocabularies`, states when its stages recorded
/// the facts at `recorded` (what [`Pipeline::run`](crate::pipeline::Pipeline::run) returns): the current level of the
/// schema and each vocabulary with facts, and every fact of them not recorded. Nothing when none has facts. Fails when
/// a recorded path names no fact of them, which a typo would.
pub fn state(schema: &str, vocabularies: &[String], recorded: &[FactPath]) -> Result<Fluency> {
    let owns = |fact: &&Fact| fact.owner == schema || vocabularies.iter().any(|vocabulary| vocabulary == fact.owner);
    let known: Vec<&Fact> = FACTS.iter().filter(owns).collect();
    if let Some(path) = recorded.iter().find(|path| !known.iter().any(|fact| at(fact, path))) {
        bail!(
            "{}",
            say(
                messages::FACT_UNKNOWN,
                &[("fact", &serde_json::to_string(path)?), ("schema", schema)]
            )
        );
    }
    let mut levels = BTreeMap::new();
    for fact in &known {
        let level = levels.entry(fact.owner.to_owned()).or_insert(0);
        *level = i64::from(fact.since).max(*level);
    }
    if levels.is_empty() {
        return Ok(Fluency::default());
    }
    let mut unrecorded: Vec<FactPath> = known
        .iter()
        .filter(|fact| !recorded.iter().any(|path| at(fact, path)))
        .map(|fact| fact.path.iter().map(|key| (*key).to_owned()).collect())
        .collect();
    unrecorded.sort_by(by_path);
    unrecorded.dedup();
    Ok(Fluency {
        fluency: Some(levels),
        unrecorded: (!unrecorded.is_empty()).then_some(unrecorded),
    })
}
