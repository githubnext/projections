//! Swift public API: the public declarations of a Swift package's modules, with their contract facts, from the
//! compiler's symbol graphs.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-swift-api` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor, Trust};
use projections_extractor_swift_api::{defaults, extract};
use serde_json::{Value, json};

pub use projections_extractor_swift_api::{Sources, api};

pub const ID: &str = "swift-public-api";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Swift public API",
        description: "Swift compiler symbol graph public declarations",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "packagePath": "Repository-relative package directory; default \".\"",
            "modules": "Modules to include; default the targets of the package's library products",
            "scratchPath": "Build directory, relative to the package; default a private one per run",
            "swiftPath": "Swift executable; default swift",
            "symbolGraphPath": "Directory of pre-generated *.symbols.json files; otherwise runs swift package dump-symbol-graph"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["Package.swift"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("symbolGraphPath").is_none()
}

/// What its tools reach over the network with `inputs`: building the package resolves its dependencies from their
/// remotes, unless it reads saved symbol graphs.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    inputs.get("symbolGraphPath").is_none().then_some(
        projections_extractor_sdk::Network::registry("package dependencies' remotes (swift package dump-symbol-graph)")
            .without_offline_mode(Some("read saved symbol graphs with symbolGraphPath")),
    )
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let symbols = named(inputs, &["symbolGraphPath"]);
    if symbols.is_empty() {
        under_input(inputs, "packagePath", &["**/*.swift"])
    } else {
        symbols
    }
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("symbolGraphPath").is_some() {
        return Vec::new();
    }
    vec![
        projections_extractor_sdk::Program::named(inputs, "swiftPath", "swift", "install Swift (https://www.swift.org/install/)")
            .from(inputs["packagePath"].as_str()),
    ]
}

/// The default pipeline of the `swift-api` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}
