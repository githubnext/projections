//! Which changes only moved versions, as a dependency or action bump does. A sweep marks those cells
//! `versionOnly`, and they don't count when projections are ranked ([`super::signal`]); extractions, comparisons and
//! pictures are the same either way. Only a projection whose definition names its version attributes
//! (`presentation.versionAttributes`, see [`attributes`]) can be version-only, and only in those attributes: any other
//! projection, a custom one whose items carry versions it shows included, counts every change.

use serde_json::Value;

/// The data attributes a definition says hold only versions (`presentation.versionAttributes`): none, so never
/// version-only, when it doesn't say. `projections explore` writes them into the built-in dependency and GitHub
/// Actions projections it proposes (`VERSION_ATTRIBUTES` in packages/extractors/catalog/src/lib.rs).
pub(super) fn attributes(definition: &Value) -> Vec<&str> {
    definition["presentation"]["versionAttributes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Entity kinds a dependency graph starts from besides workspace members: projects and their target frameworks,
/// and Swift packages' targets and products. Keep with the dependencies renderer's (`rootKinds` in
/// packages/renderers/graph/src/dependencies/kinds.ts).
const ROOT_KINDS: &[&str] = &["project", "target-framework", "target", "product"];
/// Relationship kinds that record membership rather than a dependency: NuGet's `resolved`.
const MEMBERSHIP_KINDS: &[&str] = &["resolved"];

/// Whether every change a comparison found only moved versions, as a dependency or action bump does (`v4` to `v5`,
/// `1.2.3` to `1.3.0`, one pinned commit to another), in a projection whose version `attributes` these are.
///
/// Every modified item must be the same once the versions in those attributes are masked (and its label, where the
/// label is one of their values, as a dependency's declared range is). In a dependency graph (one with roots: workspace
/// members, projects, frameworks or targets), packages installed only transitively and the dependencies between them
/// may also be added or removed, as a lockfile's churn adds and drops them; but a direct dependency (one a root
/// declares) added or removed, or a root added, removed or changed other than in its versions, is a real change.
pub(super) fn version_only(attributes: &[&str], comparison: &Value, before: &Value, after: &Value) -> bool {
    let Some(changes) = comparison["comparison"]["changes"]
        .as_array()
        .filter(|changes| !changes.is_empty() && !attributes.is_empty())
    else {
        return false;
    };
    changes.iter().all(|change| {
        let old = item(before, change, "before");
        let new = item(after, change, "after");
        match change["status"].as_str() {
            Some("modified") => matches!(
                (old, new),
                (Some(old), Some(new)) if masked(attributes, old) == masked(attributes, new)
            ),
            Some("added") => new.is_some_and(|new| transitive(after, change["collection"].as_str(), new)),
            Some("removed") => old.is_some_and(|old| transitive(before, change["collection"].as_str(), old)),
            _ => false,
        }
    })
}

/// A changed item on one side of a comparison.
fn item<'a>(document: &'a Value, change: &Value, side: &str) -> Option<&'a Value> {
    let id = change[side][0].as_str()?;
    let collection = change["collection"].as_str()?;
    document["extraction"][collection].as_array()?.iter().find(|item| item["id"] == id)
}

/// Whether a dependency graph's entity is a root: a workspace member, or a project, framework or target.
fn root(entity: &Value) -> bool {
    entity["data"]["workspaceMember"] == true || entity["kind"].as_str().is_some_and(|kind| ROOT_KINDS.contains(&kind))
}

/// Whether a dependency graph's item is only transitive: a package that isn't a root, or a dependency (or membership)
/// that no root declares. Never, in an extraction without roots: that isn't a dependency graph.
fn transitive(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    let entities = document["extraction"]["entities"].as_array();
    if !entities.is_some_and(|entities| entities.iter().any(root)) {
        return false;
    }
    match collection {
        Some("entities") => !root(item),
        Some("relationships") => {
            item["kind"].as_str().is_some_and(|kind| MEMBERSHIP_KINDS.contains(&kind))
                || entities
                    .and_then(|entities| entities.iter().find(|entity| entity["id"] == item["from"]))
                    .is_some_and(|from| !root(from))
        }
        _ => false,
    }
}

/// An item with the versions in its version attributes masked (and its label, where its label is one of their
/// values), and its evidence left out.
fn masked(attributes: &[&str], item: &Value) -> Value {
    let mut item = item.clone();
    let Some(fields) = item.as_object_mut() else {
        return item;
    };
    fields.remove("evidence");
    let label = fields.get("label").cloned();
    if label.as_ref().is_some_and(|label| {
        label.is_string()
            && attributes
                .iter()
                .any(|key| fields.get("data").is_some_and(|data| data[*key] == *label))
    }) {
        fields.insert("label".to_owned(), mask(&fields["label"]));
    }
    if let Some(data) = fields.get_mut("data") {
        mask_attributes(attributes, data);
    }
    item
}

/// Masks every version attribute's value, at any depth.
fn mask_attributes(attributes: &[&str], value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                if attributes.contains(&key.as_str()) {
                    *value = mask(value);
                } else {
                    mask_attributes(attributes, value);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| mask_attributes(attributes, item)),
        _ => {}
    }
}

/// A version attribute's value with every version-like string in it masked.
fn mask(value: &Value) -> Value {
    static VERSION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        // A commit or digest only as a whole value or after `@` (a pinned action or image), not any hash in text.
        regex::Regex::new(r"^[0-9a-f]{40}$|^[0-9a-f]{64}$|@(?:sha256:)?[0-9a-f]{40,64}\b|\bv?\d+(?:\.\d+)+(?:[-+][0-9A-Za-z.-]+)?|\bv\d+\b")
            .expect("a valid pattern")
    });
    match value {
        Value::String(text) => Value::String(VERSION.replace_all(text, "<version>").into_owned()),
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, value)| (key.clone(), mask(value))).collect()),
        other => other.clone(),
    }
}
