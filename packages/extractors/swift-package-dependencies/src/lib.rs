//! Swift package dependencies: a Swift package's graph, its products and targets, what each target depends on, and the
//! packages it uses with the versions `Package.resolved` pins. `Package.swift` is read without running it by default;
//! SwiftPM's own evaluation (`swift package dump-package`) is opt-in.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-swift-packages` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor};
use projections_extractor_swift_packages::{defaults, extract};
use serde_json::{Value, json};

pub use projections_extractor_swift_packages::runs_tools;

pub const ID: &str = "swift-package-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Swift package dependencies",
        description: "Swift package products, targets, target dependencies and package dependencies with Package.resolved versions",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "root": "Repository-relative package directory; default \".\"",
            "manifest": "\"static\" reads Package.swift without running it (default); \"dump-package\" runs swift package dump-package",
            "manifestJsonPath": "Pre-exported swift package dump-package JSON for the root package",
            "swiftPath": "Swift executable for dump-package; default swift"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["Package.swift"],
        ..Descriptor::default()
    }
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = under_input(inputs, "root", &["Package.swift", "Package.resolved"]);
    hints.extend(named(inputs, &["manifestJsonPath"]));
    hints
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if !runs_tools(inputs) {
        return Vec::new();
    }
    // A relative swiftPath is from the root package, for it and each local package it dumps.
    vec![
        projections_extractor_sdk::Program::named(inputs, "swiftPath", "swift", "install Swift (https://www.swift.org/install/)")
            .from(inputs["root"].as_str()),
    ]
}

/// What its tools reach over the network with `inputs`: evaluating a manifest with `dump-package` may resolve package
/// dependencies from their remotes; the static parser reaches nothing.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    runs_tools(inputs).then_some(
        projections_extractor_sdk::Network::registry("package dependencies' remotes (swift package dump-package)")
            .without_offline_mode(Some("read manifests with the static parser (no manifest input)")),
    )
}

/// The default pipeline of the `swift-packages` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_swift_packages::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `swift-packages` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_swift_packages::script::Script) -> Result<Value> {
    projections_extractor_swift_packages::script::collect_script(cx, script)
}
