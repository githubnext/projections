//! Cargo dependencies: a Cargo workspace's resolved package graph, direct and transitive, from `cargo metadata`,
//! imported from the revision or run with the repository's own Cargo.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-cargo-packages` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_cargo_packages::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub use projections_extractor_cargo_packages::runs_tools;

pub const ID: &str = "cargo-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Cargo dependencies",
        description: "Resolved Cargo metadata",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({"metadataPath":"Pre-exported cargo metadata JSON; otherwise runs Cargo","manifestPath":"Cargo.toml path; default Cargo.toml","cargoPath":"Cargo executable"}),
        template_inputs: None,
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "RUSTUP_HOME", "CARGO_HOME"]})),
        detects: &["Cargo.toml", "**/Cargo.toml"],
        ..Descriptor::default()
    }
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let manifest = parent(&path(inputs, "manifestPath").unwrap_or_else(|| "Cargo.toml".to_owned()));
    named_or(inputs, &["metadataPath"], under(&manifest, &["**/Cargo.toml", "Cargo.lock"]))
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("metadataPath").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "cargoPath",
        "cargo",
        "install Rust with rustup (https://rustup.rs)",
    )]
}

/// What its tools reach over the network with `inputs`: the crates registry, for `cargo metadata`, unless it reads
/// saved metadata.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    inputs
        .get("metadataPath")
        .is_none()
        .then_some(projections_extractor_sdk::Network::registry("the crates registry (cargo metadata)"))
}

/// The default pipeline of the `cargo-packages` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_cargo_packages::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `cargo-packages` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_cargo_packages::script::Script) -> Result<Value> {
    projections_extractor_cargo_packages::script::collect_script(cx, script)
}
