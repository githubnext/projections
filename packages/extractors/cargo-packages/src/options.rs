//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::MANIFEST;
use anyhow::Result;
use projections_extractor_sdk::{input, text};
use serde_json::{Value, json};

/// Where the metadata comes from: the file `inputs.metadataPath` names, or Cargo's resolve of `inputs.manifestPath`, run
/// with `inputs.cargoPath` (with trust). Each path is as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Metadata {
    /// `inputs.metadataPath`: `cargo metadata --format-version 1` output the repository holds.
    Imported(String),
    /// `inputs.manifestPath` (default [`MANIFEST`]), resolved by the Cargo executable `inputs.cargoPath` (default
    /// `cargo`).
    Resolved { manifest: String, cargo: String },
}

/// The built-in's inputs, the part [`crate::metadata`] takes. The default resolves the root's `Cargo.toml` with `cargo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub metadata: Metadata,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            metadata: Metadata::Resolved {
                manifest: MANIFEST.to_owned(),
                cargo: "cargo".to_owned(),
            },
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one. `inputs.cargoPath`
/// is read only without `inputs.metadataPath`, which runs no Cargo.
pub fn options(definition: &Value) -> Result<Options> {
    let metadata = match definition["inputs"].get("metadataPath") {
        Some(value) => Metadata::Imported(text(value, "inputs.metadataPath")?.to_owned()),
        None => Metadata::Resolved {
            manifest: input(definition, "manifestPath", Some(MANIFEST))?.to_owned(),
            cargo: input(definition, "cargoPath", Some("cargo"))?.to_owned(),
        },
    };
    check(&metadata)?;
    Ok(Options { metadata })
}

/// That `metadata`'s paths and program are what their inputs must be: nonempty strings without NULs. The metadata stage
/// checks them so too.
pub(crate) fn check(metadata: &Metadata) -> Result<()> {
    let nonempty = |value: &str, label: &str| text(&json!(value), label).map(|_| ());
    match metadata {
        Metadata::Imported(path) => nonempty(path, "inputs.metadataPath"),
        Metadata::Resolved { manifest, cargo } => {
            nonempty(manifest, "inputs.manifestPath")?;
            nonempty(cargo, "inputs.cargoPath")
        }
    }
}

/// Whether a definition with `inputs` requires `--trust`: importing metadata reads a file; resolving runs Cargo, which
/// reads the repository's configuration and build scripts' manifests.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("metadataPath").is_none()
}
