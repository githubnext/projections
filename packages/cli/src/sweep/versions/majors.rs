//! A direct dependency's major upgrade, which is never only versions: see [`major_upgrade`].

use super::{Versions, from, membership, root};
use serde_json::Value;

/// Whether a dependency graph's item is a direct dependency: a package a root declares, or a root's declaration of
/// one. A membership (NuGet's `resolved`) declares nothing.
fn direct(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    let entities = document["extraction"]["entities"].as_array().map(Vec::as_slice).unwrap_or_default();
    let declares = |relationship: &Value| !membership(relationship) && from(entities, relationship).is_some_and(root);
    match collection {
        Some("entities") => {
            !root(item)
                && document["extraction"]["relationships"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|relationship| relationship["to"] == item["id"] && declares(relationship))
        }
        Some("relationships") => declares(item),
        _ => false,
    }
}

/// Whether a modified direct dependency (see [`direct`]) moved to another major version, as TMDbLib 3.0.0 to 4.0.0
/// does: a real change, whatever happened to its edges, since a major upgrade may break its callers and drop what it
/// pulled in, while the patch and minor bumps Dependabot sends stay version-only. Any of its version attributes, on
/// its data's top level, whose [`major`] versions both sides name and differ, moved it; one only a side names didn't.
pub(super) fn major_upgrade(versions: &Versions, collection: Option<&str>, before: (&Value, &Value), after: (&Value, &Value)) -> bool {
    let ((before, old), (after, new)) = (before, after);
    versions.requirements
        && (direct(before, collection, old) || direct(after, collection, new))
        && versions.attributes.iter().any(|key| {
            let majors = (
                old["data"][*key].as_str().and_then(major),
                new["data"][*key].as_str().and_then(major),
            );
            matches!(majors, (Some(old), Some(new)) if old != new)
        })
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
