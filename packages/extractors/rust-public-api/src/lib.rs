//! Rust public API, from rustdoc's JSON output: the default pipeline of the
//! [`projections_extractor_rust_api`] library's stages.

use anyhow::Result;
use projections_extractor_rust_api::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub use projections_extractor_rust_api::{Dependency, FORMAT_VERSIONS, api};

pub const ID: &str = "rust-public-api";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rust public API",
        description: "rustdoc JSON public items",
        schema: "api/v0",
        renderer: "api",
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "manifestPath": "Cargo.toml path; default Cargo.toml",
            "package": "Package to document in a workspace",
            "toolchain": "rustup toolchain with rustdoc JSON, such as a pinned nightly",
            "features": "Features to enable",
            "allFeatures": "Enable every feature",
            "noDefaultFeatures": "Disable default features",
            "rustflags": "rustc flags for every crate built, such as a --cfg",
            "rustdocflags": "rustdoc flags, such as a --cfg",
            "cargoPath": "Cargo executable",
            "rustdocJson": "Pre-generated rustdoc JSON file; otherwise runs cargo rustdoc"
        }),
        template_inputs: Some(json!({"toolchain": "nightly"})),
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "RUSTUP_HOME", "CARGO_HOME"]})),
        detects: &["Cargo.toml", "**/Cargo.toml"],
        ..Descriptor::default()
    }
}

pub fn runs_tools(inputs: &Value) -> bool {
    inputs.get("rustdocJson").is_none()
}

/// What its tools reach over the network with `inputs`: the crates registry, for `cargo metadata` and `cargo rustdoc`,
/// unless it reads saved rustdoc JSON.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    inputs
        .get("rustdocJson")
        .is_none()
        .then_some(projections_extractor_sdk::Network::registry("the crates registry (cargo)"))
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let rustdoc = named(inputs, &["rustdocJson"]);
    if !rustdoc.is_empty() {
        return rustdoc;
    }
    under(
        &parent(&path(inputs, "manifestPath").unwrap_or_else(|| "Cargo.toml".to_owned())),
        &["**/*.rs", "**/Cargo.toml"],
    )
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("rustdocJson").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "cargoPath",
        "cargo",
        "install Rust with rustup (https://rustup.rs)",
    )]
}

pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}
