//! The CI artifact contract, as the schemas package generates it from
//! `packages/schemas/src/artifact.ts`: the manifest versions this reader
//! accepts, where each document lives in each version's layout, and the
//! limits of what the CLI imports. Nothing here restates a path or a limit.

use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

/// Where a role's document lives: `<prefix><id><suffix>`.
#[derive(Deserialize)]
struct Location {
    prefix: String,
    suffix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comparator {
    pub(super) since: u64,
    pub(super) max_bytes: usize,
    pub(super) max_path_length: usize,
    pub(super) prefix: String,
    pub(super) suffix: String,
}

/// Where a renderer file of one kind lives: `<prefix><sha256><suffix>`, at most `max_bytes`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RendererFile {
    pub(super) prefix: String,
    pub(super) suffix: String,
    pub(super) max_bytes: usize,
}

/// Where a version 3 artifact keeps its renderers' files, by kind.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Renderer {
    pub(super) since: u64,
    pub(super) max_path_length: usize,
    pub(super) files: BTreeMap<String, RendererFile>,
}

/// How much one artifact may hold.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profile {
    /// The most projections the manifest lists.
    pub(super) projections: usize,
    /// The largest manifest, in bytes.
    pub(super) manifest_bytes: usize,
    /// The largest document of each role, in bytes.
    document_bytes: BTreeMap<String, usize>,
}

impl Profile {
    /// The largest document of `role` (`extraction` or `verification`), in bytes.
    pub(super) fn document_bytes(&self, role: &str) -> usize {
        self.document_bytes[role]
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profiles {
    cli_import: Profile,
}

/// A pull request artifact page, which the CLI writes and the Action publishes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequestArtifact {
    /// The largest page GitHub takes, in bytes.
    pub(super) max_bytes: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Contract {
    pub(super) comparator: Comparator,
    pub(super) pull_request_artifact: PullRequestArtifact,
    pub(super) renderer: Renderer,
    /// The manifest's path at an artifact's root.
    pub(super) manifest: String,
    /// What a projection ID may be, as an anchored regular expression.
    #[serde(rename = "projectionId", deserialize_with = "pattern")]
    projection_id: regex::Regex,
    /// The manifest versions a reader accepts.
    versions: Vec<u64>,
    /// Each version's layout: role to location.
    layouts: BTreeMap<String, BTreeMap<String, Location>>,
    profiles: Profiles,
}

/// A regular expression the contract states as a string.
fn pattern<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<regex::Regex, D::Error> {
    regex::Regex::new(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

impl Contract {
    /// Whether `id` is a projection ID, which names no directory: only then may it name a document's path.
    pub(super) fn identifier(&self, id: &str) -> bool {
        self.projection_id.is_match(id)
    }

    /// `version` when a reader accepts manifests of it.
    pub(super) fn readable(&self, version: &serde_json::Value) -> Option<u64> {
        version.as_u64().filter(|version| self.versions.contains(version))
    }

    /// The path of projection `id`'s `role` document in an artifact of manifest `version`.
    pub(super) fn path(&self, id: &str, role: &str, version: u64) -> String {
        let location = &self.layouts[&version.to_string()][role];
        format!("{}{id}{}", location.prefix, location.suffix)
    }

    /// What the CLI imports.
    pub(super) fn import(&self) -> &Profile {
        &self.profiles.cli_import
    }
}

/// The contract, from `packages/schemas/fixtures/artifact-contract.json`.
pub(super) static CONTRACT: LazyLock<Contract> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../schemas/fixtures/artifact-contract.json"))
        .expect("the generated artifact contract is valid")
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_places_every_role_where_its_version_says_and_imports_what_the_engine_reads() {
        assert_eq!(CONTRACT.manifest, "projections.artifact.json");
        assert!(CONTRACT.identifier("api.verification") && CONTRACT.identifier(&"z".repeat(100)));
        for id in ["../outside", "a/b", "", ".hidden", &"z".repeat(101)] {
            assert!(!CONTRACT.identifier(id), "{id}");
        }
        assert_eq!(CONTRACT.readable(&serde_json::json!(0)), Some(0));
        assert_eq!(CONTRACT.readable(&serde_json::json!(1)), Some(1));
        assert_eq!(CONTRACT.readable(&serde_json::json!(2)), Some(2));
        assert_eq!(CONTRACT.readable(&serde_json::json!(3)), Some(3));
        assert_eq!(CONTRACT.readable(&serde_json::json!(4)), None);
        assert_eq!(CONTRACT.renderer.since, 3);
        assert_eq!(CONTRACT.renderer.files["document"].prefix, "renderers/");
        assert_eq!(CONTRACT.path("api", "extraction", 1), "projections/api.json");
        assert_eq!(CONTRACT.path("api", "verification", 1), "verifications/api.json");
        // Version 0's verification of `api` is version 0's extraction of `api.verification`: why version 1 exists.
        assert_eq!(
            CONTRACT.path("api", "verification", 0),
            CONTRACT.path("api.verification", "extraction", 0)
        );
        // An extraction the CLI imports is a document it reads back whole.
        assert_eq!(CONTRACT.import().document_bytes("extraction"), crate::artifact::MAX_DOCUMENT_BYTES);
    }
}
