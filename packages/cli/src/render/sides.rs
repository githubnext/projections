//! How the text names a comparison's sides.

use crate::runtime::short;
use serde_json::Value;

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// Describes a saved extraction's revision, such as "commit 1a2b3c4d5e6f".
pub fn revision(document: &Value) -> String {
    let revision = &document["provenance"]["revision"];
    let commit = short(text(&revision["commit"]));
    if revision["kind"] == "working-tree" {
        if revision["dirty"] == true {
            format!("the working tree (uncommitted changes on {commit})")
        } else {
            format!("the working tree (no changes from {commit})")
        }
    } else {
        format!("commit {commit}")
    }
}

/// [`revision`], and the CI run whose artifact it is when it was imported rather than extracted here:
/// `commit 1a2b3c4d5e6f (CI run 42)`.
pub(super) fn sourced(document: &Value) -> String {
    match document["provenance"]["execution"]["ci"]["run"].as_u64() {
        Some(run) => format!("{} (CI run {run})", revision(document)),
        None => revision(document),
    }
}
