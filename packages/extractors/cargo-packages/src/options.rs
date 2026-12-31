//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::MANIFEST;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, text};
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
        Some(value) => Metadata::Imported(
            text(value, "inputs.metadataPath")
                .map_err(|error| invalid("metadataPath", &error))?
                .to_owned(),
        ),
        None => Metadata::Resolved {
            manifest: input(definition, "manifestPath", Some(MANIFEST))
                .map_err(|error| invalid("manifestPath", &error))?
                .to_owned(),
            cargo: input(definition, "cargoPath", Some("cargo"))
                .map_err(|error| invalid("cargoPath", &error))?
                .to_owned(),
        },
    };
    check(&metadata)?;
    Ok(Options { metadata })
}

/// That `metadata`'s paths and program are what their inputs must be: nonempty strings without NULs. The metadata stage
/// checks them so too.
pub(crate) fn check(metadata: &Metadata) -> Result<()> {
    let nonempty = |value: &str, name: &str| {
        text(&json!(value), &format!("inputs.{name}"))
            .map(|_| ())
            .map_err(|error| invalid(name, &error))
    };
    match metadata {
        Metadata::Imported(path) => nonempty(path, "metadataPath"),
        Metadata::Resolved { manifest, cargo } => {
            nonempty(manifest, "manifestPath")?;
            nonempty(cargo, "cargoPath")
        }
    }
}

/// The failure of `inputs.{name}`, one of the built-in's inputs, that isn't what it must be, for `error`.
pub(crate) fn invalid(name: &str, error: &anyhow::Error) -> anyhow::Error {
    let (what, instead) = match name {
        "metadataPath" => (
            "a file in the repository",
            "set it to the cargo metadata JSON file's path, relative to the project",
        ),
        "manifestPath" => (
            "a file in the repository",
            "set it to the workspace's Cargo.toml, relative to the project",
        ),
        "cargoPath" => ("a program", "set it to the Cargo executable's name or path"),
        _ => ("what this extractor reads", "fix it"),
    };
    fail(
        format!("inputs.{name} isn't {what}: {instead}"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// Whether a definition with `inputs` requires `--trust`: importing metadata reads a file; resolving runs Cargo, which
/// reads the repository's configuration and build scripts' manifests.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("metadataPath").is_none()
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}
