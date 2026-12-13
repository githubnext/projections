//! A direct dependency's major upgrade, which is never only versions: see [`major_upgrade`].

use super::{Versions, from, membership, root};
use serde_json::Value;

/// Whether a dependency graph's item is a direct dependency: a root's declaration of a package (see [`declares`]), or a
/// package a root declares, or one nothing reaches that isn't marked transitive (`data.transitive`), as a package a
/// Swift manifest declares but no target uses.
fn direct(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    let entities = document["extraction"]["entities"].as_array().map(Vec::as_slice).unwrap_or_default();
    match collection {
        Some("entities") => {
            let mut incoming = document["extraction"]["relationships"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|relationship| relationship["to"] == item["id"])
                .peekable();
            let unreached = incoming.peek().is_none();
            !root(item)
                && (incoming.any(|relationship| declares(entities, relationship)) || (unreached && item["data"]["transitive"] != true))
        }
        Some("relationships") => declares(entities, item),
        _ => false,
    }
}

/// Whether a relationship is a root's declaration of a dependency: from a root, and neither a membership (NuGet's
/// `resolved`) nor one its extractor marks indirect (`data.indirect`, as Go's `// indirect` requirements are, which
/// go-dependencies draws from the module that lists them).
fn declares(entities: &[Value], relationship: &Value) -> bool {
    !membership(relationship) && relationship["data"]["indirect"] != true && from(entities, relationship).is_some_and(root)
}

/// Whether a modified direct dependency (see [`direct`]) moved to another major version, as TMDbLib 3.0.0 to 4.0.0
/// does: a real change, whatever happened to its edges, since a major upgrade may break its callers and drop what it
/// pulled in, while the patch and minor bumps Dependabot sends stay version-only. Any version in its version attributes
/// (on its data's top level, and at any depth within them, as Xcode's per-project pins are), whose [`major`] versions
/// both sides name at the same place and differ, moved it; one only a side names didn't.
pub(super) fn major_upgrade(versions: &Versions, collection: Option<&str>, before: (&Value, &Value), after: (&Value, &Value)) -> bool {
    let ((before, old), (after, new)) = (before, after);
    versions.requirements
        && (direct(before, collection, old) || direct(after, collection, new))
        && versions.attributes.iter().any(|key| {
            let (mut olds, mut news) = (Vec::new(), Vec::new());
            leaves(&old["data"][*key], String::new(), &mut olds);
            leaves(&new["data"][*key], String::new(), &mut news);
            olds.iter().any(|(place, old)| {
                news.iter()
                    .find(|(other, _)| other == place)
                    .is_some_and(|(_, new)| matches!((major(old), major(new)), (Some(old), Some(new)) if old != new))
            })
        })
}

/// The text values in a version attribute's value, at any depth, each with its place in it (keys and indexes joined
/// by `/`): the value itself at `""` when it is text.
fn leaves<'a>(value: &'a Value, place: String, found: &mut Vec<(String, &'a str)>) {
    match value {
        Value::String(text) => found.push((place, text)),
        Value::Object(fields) => {
            for (key, value) in fields {
                leaves(value, format!("{place}/{key}"), found);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                leaves(value, format!("{place}/{index}"), found);
            }
        }
        _ => {}
    }
}

/// A version's major version by SemVer: its first number, with its second below 1.0, where `0.3` to `0.4` may break
/// as `3.x` to `4.x` does. A requirement's is its first version's (`~> 3.0, >= 3.0.1`: 3). A commit or digest has
/// none.
#[derive(PartialEq, Eq, Debug)]
struct Major(u64, Option<u64>);

/// The [`Major`] version of the first version in a version attribute's value, if any.
fn major(text: &str) -> Option<Major> {
    if COMMIT.is_match(text) {
        return None;
    }
    let captures = MAJOR.captures(text)?;
    let first = captures[1].parse().ok()?;
    let second = captures.get(2).and_then(|second| second.as_str().parse().ok());
    Some(Major(first, second.filter(|_| first == 0)))
}

/// A whole value that is a commit or a digest, which has no major version.
static COMMIT: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$").expect("a valid pattern"));

/// A version's first two numbers, after any `go` or `v` and a Python epoch.
static MAJOR: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"(?:^|[^0-9A-Za-z])(?:go|v)?(?:\d+!)?(\d+)(?:\.(\d+))?").expect("a valid pattern"));
