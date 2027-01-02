//! The infrastructure graph a what-if result describes: listed resources, containment, references and template
//! dependencies, each a function over the resources the stages share.

mod containment;
mod dependencies;
mod references;
mod resources;

pub use containment::{contain, container, resource_group_entity};
pub use dependencies::{declared, lookup, template_dependencies};
pub use references::{references, resolve};
pub use resources::{KIND_RESOURCE, KIND_RESOURCE_GROUP, action, listed, resource_entity};

use crate::resource_id::ResourceId;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, relationship};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One resource the deployment leaves in its scope.
#[derive(Debug, Clone, PartialEq)]
pub struct Resource {
    /// Its parsed ID, whose key is its entity's ID.
    pub id: ResourceId,
    /// The entity drawn for it: its kind, label and data (type, action, safe values, …).
    pub entity: Value,
    /// Its payload as what-if predicts it, unredacted: `after`, else `before`. References are read from it.
    pub payload: Value,
}

/// The listed resources, by key (the lower-cased resource ID).
pub type Resources = BTreeMap<String, Resource>;

/// A reference from one listed resource to another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reference {
    /// The property paths that hold it (`ipConfigurations.subnet`), drawn as `data.attributes`.
    pub attributes: BTreeSet<String>,
    /// Whether a template `dependsOn` declares it, drawn as `data.dependsOn`.
    pub depends_on: bool,
}

/// The references between listed resources, by (from, to) key.
pub type References = BTreeMap<(String, String), Reference>;

/// The result holding the changes, once neither level reports an error or an unsuccessful status.
pub fn succeeded(document: &Value) -> Result<&Value> {
    // The REST response nests the result under `properties`; the CLI prints it flattened.
    let result = match document.get("changes") {
        Some(_) => document,
        None => &document["properties"],
    };
    for level in [document, result] {
        if let Some(error) = level.get("error").filter(|e| !e.is_null()) {
            return Err(fail(
                "Azure's what-if failed: fix what the first error says, then run it again",
                Some(Diagnostic::new(format!(
                    "What-if failed: {}",
                    error["message"].as_str().unwrap_or("unknown error")
                ))),
            ));
        }
        if let Some(status) = level["status"].as_str()
            && !status.eq_ignore_ascii_case("Succeeded")
        {
            return Err(fail(
                "The what-if didn't succeed: save its result again once it has",
                Some(Diagnostic::new(format!("What-if status is {status}, not Succeeded"))),
            ));
        }
    }
    Ok(result)
}

/// The `references` relationships the references draw, with their attributes and whether a `dependsOn` declares them,
/// their data in the form the extraction's writer reads ([`projections_extractor_sdk::numbers::mark_data`]), so an
/// attribute is written as the payload names it.
pub fn reference_edges(references: &References) -> Vec<Value> {
    let mut edges: Vec<Value> = references
        .iter()
        .map(|((from, to), reference)| {
            let mut edge = relationship("references", from, to);
            edge["confidence"] = json!("derived");
            let mut data = Map::new();
            if !reference.attributes.is_empty() {
                data.insert("attributes".into(), json!(reference.attributes));
            }
            if reference.depends_on {
                data.insert("dependsOn".into(), json!(true));
            }
            edge["data"] = Value::Object(data);
            edge
        })
        .collect();
    projections_extractor_sdk::numbers::mark_data(&mut edges);
    edges
}
