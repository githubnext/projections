//! Which changes only moved versions, as a dependency or action bump does. A sweep marks those cells
//! `versionOnly`, and they don't count when projections are ranked ([`super::signal`]); extractions, comparisons and
//! pictures are the same either way. Only dependency-like projections ([`Versioning`]) can be version-only, and only in
//! their version attributes: a custom projection whose items carry versions shows them.

use serde_json::Value;

/// How a dependency-like projection's items carry versions, the only projections whose changes can be version-only.
/// It is told by the definition's renderer, which says what its items are: `dependencies` (packages and the
/// dependencies between them, each with its `version`) or `github-actions` (jobs and the actions, reusable
/// workflows and images they pin). Any other projection, a custom one whose items happen to carry versions
/// included, is never version-only: a version there is what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Versioning {
    Dependencies,
    Actions,
}

impl Versioning {
    pub(super) fn of(definition: &Value) -> Option<Self> {
        match definition["renderer"].as_str()? {
            "dependencies" => Some(Self::Dependencies),
            "github-actions" => Some(Self::Actions),
            _ => None,
        }
    }

    /// The data fields that hold an item's version, at any depth.
    fn attributes(self) -> &'static [&'static str] {
        match self {
            // A package's version, a declaration's range and the version it resolved to, a pinned revision.
            Self::Dependencies => &["version", "resolved", "revision"],
            // An action's ref, a reusable workflow's `@ref`, an image's tag or digest.
            Self::Actions => &["ref", "uses", "image"],
        }
    }
}

/// Entity kinds a dependency graph starts from besides workspace members: projects and their target frameworks,
/// and Swift packages' targets and products. Keep with the dependencies renderer's (`rootKinds` in
/// packages/renderers/graph/src/dependencies/kinds.ts).
const ROOT_KINDS: &[&str] = &["project", "target-framework", "target", "product"];
/// Relationship kinds that record membership rather than a dependency: NuGet's `resolved`.
const MEMBERSHIP_KINDS: &[&str] = &["resolved"];

/// Whether every change a comparison found only moved versions, as a dependency or action bump does (`v4` to `v5`,
/// `1.2.3` to `1.3.0`, one pinned commit to another), for a projection that carries versions as `versioning` says.
///
/// Every modified item must be the same once its version attributes are masked (and its label, where the label is
/// its version, as a dependency's declared range is). In a dependency graph, packages installed only transitively
/// and the dependencies between them may also be added or removed, as a lockfile's churn adds and drops them; but a
/// direct dependency (one a workspace member, project or target declares) added or removed, or a workspace member
/// added, removed or changed other than in its own version, is a real change.
pub(super) fn version_only(versioning: Versioning, comparison: &Value, before: &Value, after: &Value) -> bool {
    let Some(changes) = comparison["comparison"]["changes"].as_array().filter(|changes| !changes.is_empty()) else {
        return false;
    };
    changes.iter().all(|change| {
        let old = item(before, change, "before");
        let new = item(after, change, "after");
        match change["status"].as_str() {
            Some("modified") => matches!(
                (old, new),
                (Some(old), Some(new)) if masked(versioning, old) == masked(versioning, new)
            ),
            Some("added") if versioning == Versioning::Dependencies => {
                new.is_some_and(|new| transitive(after, change["collection"].as_str(), new))
            }
            Some("removed") if versioning == Versioning::Dependencies => {
                old.is_some_and(|old| transitive(before, change["collection"].as_str(), old))
            }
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
/// that no root declares.
fn transitive(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    match collection {
        Some("entities") => !root(item),
        Some("relationships") => {
            item["kind"].as_str().is_some_and(|kind| MEMBERSHIP_KINDS.contains(&kind))
                || document["extraction"]["entities"]
                    .as_array()
                    .and_then(|entities| entities.iter().find(|entity| entity["id"] == item["from"]))
                    .is_some_and(|from| !root(from))
        }
        _ => false,
    }
}

/// An item with the versions in its version attributes masked (and its label, where its label is its version), and
/// its evidence left out.
fn masked(versioning: Versioning, item: &Value) -> Value {
    let mut item = item.clone();
    let Some(fields) = item.as_object_mut() else {
        return item;
    };
    fields.remove("evidence");
    let version = fields.get("data").and_then(|data| data["version"].as_str()).map(str::to_owned);
    if version.is_some() && fields.get("label").and_then(Value::as_str) == version.as_deref() {
        fields.insert("label".to_owned(), mask(&fields["label"]));
    }
    if let Some(data) = fields.get_mut("data") {
        mask_attributes(versioning.attributes(), data);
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
