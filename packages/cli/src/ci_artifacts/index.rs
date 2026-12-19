//! What CI artifacts hold: each verified extraction, and each projection a
//! run recorded without a document.

use super::{CONTRACT, ComparatorCopy, Origin};
use crate::artifact;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// One extraction an artifact holds.
#[derive(Clone)]
pub(super) struct Held {
    pub(super) commit: String,
    pub(super) id: String,
    pub(super) digest: String,
    pub(super) document: Value,
    pub(super) comparator: Option<ComparatorCopy>,
    pub(super) origin: Origin,
}

/// A projection an artifact records at a commit without a document: a run
/// that didn't produce it (`not-produced`) or in which it failed (`error`).
#[derive(Clone)]
pub(super) struct Unproduced {
    pub(super) commit: String,
    pub(super) id: String,
    pub(super) status: String,
    pub(super) reason: String,
    pub(super) origin: Origin,
}

/// What the artifacts hold.
#[derive(Default)]
pub(super) struct Index {
    /// Keep failed and unverifiable entries distinct from projections the revision never defined.
    pub(super) listed: BTreeMap<String, BTreeSet<String>>,
    pub(super) held: Vec<Held>,
    pub(super) unproduced: Vec<Unproduced>,
}

impl Index {
    pub(super) fn extend(&mut self, other: Index) {
        for (commit, ids) in other.listed {
            self.listed.entry(commit).or_default().extend(ids);
        }
        self.held.extend(other.held);
        self.unproduced.extend(other.unproduced);
    }

    /// What the artifacts record about `id` at `commit` when none holds its
    /// extraction with the active definition: a run that didn't produce it or
    /// in which it failed, or one that projected it with another definition.
    pub(super) fn recorded(&self, commit: &str, id: &str) -> Option<String> {
        let run = |origin: &Origin| format!("run {}", origin.run);
        if let Some(unproduced) = self.unproduced.iter().find(|entry| entry.commit == commit && entry.id == id) {
            let what = if unproduced.status == "not-produced" {
                "didn't produce it"
            } else {
                "failed to project it"
            };
            return Some(format!("{} {what} ({})", run(&unproduced.origin), unproduced.reason));
        }
        self.held
            .iter()
            .find(|held| held.commit == commit && held.id == id)
            .map(|held| format!("{} projected it with another definition", run(&held.origin)))
    }
}

/// The extractions an artifact directory holds, each at the path its
/// manifest version's layout gives it and checked against the manifest's
/// SHA-256 and its own digest, and the projections its run recorded at the
/// commit it projected without a document.
pub(super) fn extractions(directory: &Path, manifest: &Value, origin: &Origin) -> Result<Index> {
    let manifest_path = directory.join(&CONTRACT.manifest);
    let version = CONTRACT.readable(&manifest["version"]).with_context(|| {
        format!(
            "{} is not a projections.artifact manifest of a version this CLI reads",
            manifest_path.display()
        )
    })?;
    let limit = CONTRACT.import().document_bytes("extraction");
    let comparators = super::comparators::read(directory, manifest, version)?;
    super::renderers::verify(directory, manifest, version)?;
    let mut held = Vec::new();
    let mut unproduced = Vec::new();
    // The commit a run projected; an earlier version's comparison names two, and records no failure by commit.
    let projected = manifest["subject"]["revision"].as_str();
    if version >= CONTRACT.comparator.since {
        projected.context("Missing artifact revision")?;
    }
    let mut listed = BTreeMap::new();
    if let Some(commit) = projected {
        let entries = manifest["projections"].as_array().context("Missing artifact projections")?;
        listed.insert(
            commit.to_owned(),
            entries.iter().filter_map(|entry| entry["id"].as_str().map(str::to_owned)).collect(),
        );
    }
    for entry in manifest["projections"].as_array().into_iter().flatten() {
        if let (Some(commit), Some(id), Some(status @ ("not-produced" | "error"))) =
            (projected, entry["id"].as_str(), entry["status"].as_str())
        {
            let reason = unproduced_reason(entry, status);
            unproduced.push(Unproduced {
                commit: commit.to_owned(),
                id: id.to_owned(),
                status: status.to_owned(),
                reason,
                origin: origin.clone(),
            });
            continue;
        }
        let (Some(file), Some(sha256), Some(id)) = (entry["path"].as_str(), entry["sha256"].as_str(), entry["id"].as_str()) else {
            continue;
        };
        ensure!(CONTRACT.identifier(id), "Invalid projection ID {id} in {}", manifest_path.display());
        let comparator = if version >= CONTRACT.comparator.since && entry.get("comparator").is_some() {
            let path = entry["comparator"].as_str().context("Invalid comparator reference")?;
            Some(ComparatorCopy {
                project: manifest["project"].as_str().unwrap_or_default().to_owned(),
                path: path.to_owned(),
                bytes: comparators
                    .get(path)
                    .with_context(|| format!("Unlisted comparator {path}"))?
                    .clone(),
            })
        } else {
            None
        };
        ensure!(
            file == CONTRACT.path(id, "extraction", version),
            "Invalid document path {file} in {}",
            manifest_path.display()
        );
        let bytes = artifact::read_artifact(&directory.join(file), limit)?;
        if artifact::byte_sha256(&bytes) != sha256 {
            // A document that fails its own checks is skipped, never used.
            continue;
        }
        let Ok(document) = artifact::parse(std::str::from_utf8(&bytes)?) else {
            continue;
        };
        let sides = match document["format"].as_str() {
            Some("projections.extraction") => vec![document],
            Some("projections.comparison") => {
                vec![document["before"].clone(), document["after"].clone()]
            }
            _ => continue,
        };
        for side in sides {
            let Ok(side) = artifact::validate_extraction(&side) else {
                continue;
            };
            let revision = &side["provenance"]["revision"];
            if version >= CONTRACT.comparator.since {
                if projected != revision["commit"].as_str() {
                    continue;
                }
                ensure!(
                    artifact::custom_comparator(&side["provenance"]["definition"]).is_some() == comparator.is_some(),
                    "Invalid comparator reference for {id}"
                );
            }
            if revision["kind"] != "commit" || revision["dirty"] != false || side["projection"]["id"] != id {
                continue;
            }
            held.push(Held {
                commit: revision["commit"].as_str().unwrap_or_default().to_owned(),
                id: id.to_owned(),
                digest: side["provenance"]["definitionDigest"].as_str().unwrap_or_default().to_owned(),
                document: side,
                comparator: comparator.clone(),
                origin: origin.clone(),
            });
        }
    }
    Ok(Index { listed, held, unproduced })
}

/// Why CI didn't project the projection a manifest's `entry` lists with `status`: its first diagnostic's code and
/// message, the message [`crate::runtime::shortened`] so a long one keeps its end, the envelope's first error and where
/// the run's log is; else the status.
fn unproduced_reason(entry: &Value, status: &str) -> String {
    entry["diagnostics"]
        .as_array()
        .and_then(|diagnostics| diagnostics.first())
        .map(|diagnostic| {
            let message = diagnostic["message"].as_str().unwrap_or_default();
            let message = crate::runtime::shortened(message, super::constants::MAX_UNPRODUCED_REASON_CHARS);
            format!("{}: {message}", diagnostic["code"].as_str().unwrap_or("RUNNER_ERROR"))
        })
        .unwrap_or_else(|| status.to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_diagnostic_s_reason_keeps_its_first_error_and_the_log_reference() {
        let end = ". First: src/App.cs:12 CS0103. What the tool said is in the run's log \
                   (https://github.com/example/shop/actions/runs/4242/attempts/2).";
        let message = format!("{}…{end}", "x".repeat(500));
        let entry = serde_json::json!({"diagnostics": [{"code": "RUNNER_ERROR", "message": message}]});
        let reason = super::unproduced_reason(&entry, "error");
        assert!(reason.starts_with("RUNNER_ERROR: xxx") && reason.ends_with(end), "{reason}");
        assert_eq!(
            reason.chars().count(),
            "RUNNER_ERROR: ".len() + super::super::constants::MAX_UNPRODUCED_REASON_CHARS
        );
        assert_eq!(super::unproduced_reason(&serde_json::json!({}), "not-produced"), "not-produced");
    }
}
