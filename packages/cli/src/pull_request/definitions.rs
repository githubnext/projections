//! The projection definitions a pull request's revisions hold, so `pr` can say where it looked for them.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use crate::runtime::Runner;

/// What `pr` reads definitions from, for messages that say where it looked.
const COMMITTED_ONLY: &str = "projections pr reads only the definitions committed at the pull request's merge base and head, never a local checkout's working tree: commit a projection's definition to the base branch to review pull requests with it";

/// The definitions the merge base and head hold, when they can be read. With nothing named, a review fails when there
/// is nothing to compare, saying where it looked. With projections named, a revision whose definitions can't be read is
/// the comparison's to report: one that only the merge base defines can still be compared.
pub(super) fn inventory(runner: &Runner, merge_base: &str, head: &str, ids: &[String]) -> Result<Option<Definitions>> {
    let definitions = match read(runner, &[merge_base, head]) {
        Ok(definitions) => definitions,
        Err(_) if !ids.is_empty() => return Ok(None),
        Err(error) => return Err(error),
    };
    ensure!(
        !ids.is_empty() || !definitions.valid.is_empty(),
        "{}",
        nothing_to_compare(&definitions, merge_base, head)
    );
    Ok(Some(definitions))
}

/// The projections a pull request's revisions hold definition files for.
pub(super) struct Definitions {
    /// The IDs of the valid definitions.
    valid: BTreeSet<String>,
    /// The IDs of the definition files that aren't valid, where a file names one.
    invalid: BTreeSet<String>,
    /// The paths of the definition files that aren't valid.
    invalid_paths: BTreeSet<String>,
}

/// The projections the `revisions` define, as the comparison reads them.
fn read(runner: &Runner, revisions: &[&str]) -> Result<Definitions> {
    let mut found = Definitions {
        valid: BTreeSet::new(),
        invalid: BTreeSet::new(),
        invalid_paths: BTreeSet::new(),
    };
    for revision in revisions {
        let (valid, invalid) = runner.discover_all(revision)?;
        for definition in valid {
            found.valid.insert(definition["id"].as_str().context("Missing ID")?.to_owned());
        }
        for file in invalid {
            found.invalid.extend(file["id"].as_str().map(str::to_owned));
            found.invalid_paths.extend(file["path"].as_str().map(str::to_owned));
        }
    }
    Ok(found)
}

/// Why a pull request whose merge base and head define no projections has nothing to compare.
fn nothing_to_compare(definitions: &Definitions, merge_base: &str, head: &str) -> String {
    let mut message = format!(
        "Neither the merge base ({merge_base}) nor the head ({head}) of the pull request defines any projections, so there is nothing to compare."
    );
    if !definitions.invalid_paths.is_empty() {
        let paths: Vec<&str> = definitions.invalid_paths.iter().map(String::as_str).collect();
        message.push_str(&format!(" These definition files aren't valid: {}.", paths.join(", ")));
    }
    format!("{message} {COMMITTED_ONLY}")
}

/// Says, for each projection the batch names that neither the merge base nor the head defines, where `pr` looked: the
/// shared diagnostic would name places, such as the working tree, that a pull request's isolated cache doesn't have.
/// An item the batch resolved a definition for (a built-in it found by ID, say) failed for another reason, as did one
/// that either revision has a definition file for, valid or not, so their diagnostics stay as they are.
pub(super) fn explain_undefined(comparisons: &mut Value, definitions: Option<&Definitions>, merge_base: &str, head: &str) {
    let Some(definitions) = definitions else {
        return;
    };
    for item in comparisons["results"].as_array_mut().into_iter().flatten() {
        let Some(id) = item["id"].as_str().map(str::to_owned) else {
            continue;
        };
        let known = definitions.valid.contains(&id) || definitions.invalid.contains(&id);
        if item["status"] != "error" || item.get("definition").is_some() || known {
            continue;
        }
        let message = format!(
            "Projection {id} is not defined at the merge base ({merge_base}) or the head ({head}) of the pull request. {COMMITTED_ONLY}"
        );
        for diagnostic in item["diagnostics"].as_array_mut().into_iter().flatten() {
            diagnostic["message"] = json!(message);
        }
    }
}
