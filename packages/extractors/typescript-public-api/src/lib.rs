//! TypeScript compiler public export model.
//!
//! Runs in the Node helper shipped with Projections (`../typescript-support`), using the repository's own
//! TypeScript compiler's checker. The helper runs the default composition of the built-in's public library,
//! `@githubnext/projections-sdk/extractors/typescript-public-api` (`src/typescript.ts`).

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub const ID: &str = "typescript-public-api";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

/// How this extractor reads a package's public API from its `package.json`, for proposing definitions without running
/// it (`projections explore`, through the catalog's `candidacy`): the rules its Node helper applies, pinned to it by
/// shared cases.
pub use projections_extractor_typescript_support::manifest;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "TypeScript public API",
        description: "TypeScript compiler public export model",
        schema: "api/v0",
        renderer: "api",
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({"tsconfig":"tsconfig.json path","tsconfigs":"Several tsconfig.json paths, instead of tsconfig","entrypoints":"Source paths, an export subpath-to-source map (null excludes a subpath, as in exports), or several packages' maps in an array"}),
        template_inputs: None,
        // Checking a mid-size package with a cold cache outlasts the 30-second default; explore sizes each proposal's own.
        template_execution: None,
        detects: &["tsconfig*.json", "**/tsconfig*.json"],
        ..Descriptor::default()
    }
}

/// Always: it loads the TypeScript compiler installed in the repository (`node_modules`), which is repository code.
pub fn runs_tools(_inputs: &Value) -> bool {
    true
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    const SOURCES: &[&str] = &[
        "**/*.ts",
        "**/*.tsx",
        "**/*.mts",
        "**/*.cts",
        "**/package.json",
        "**/tsconfig*.json",
    ];
    let configurations = named(inputs, &["tsconfig", "tsconfigs"]);
    if configurations.is_empty() {
        return under(".", SOURCES);
    }
    // Each configuration, whatever it is called, and its directory: its project's sources, packages and configuration.
    configurations
        .iter()
        .flat_map(|tsconfig| [vec![tsconfig.clone()], under(&parent(tsconfig), SOURCES)].concat())
        .collect()
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(_inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    vec![projections_extractor_sdk::Program::fixed(
        "node",
        projections_extractor_typescript_support::INSTALL_NODE,
    )]
}

pub fn collect(cx: &Context) -> Result<Value> {
    match projections_extractor_typescript_support::present_inputs(cx)? {
        // Present, also when the definition declares no paths and the helper finds the project.
        Some(request) => {
            // A grouped definition that runs out of heap at this revision reads its packages one at a time.
            let mut extraction = projections_extractor_typescript_support::grouped::collect_grouped(
                &request,
                projections_extractor_sdk::apart::reading_apart(),
                |only| projections_extractor_typescript_support::node_helper_reading(cx, &request, only),
            )?;
            extraction["presence"] = json!("present");
            Ok(extraction)
        }
        // A revision without the declared configuration or entrypoints (before they were added) has no API.
        None => Ok(projections_extractor_sdk::extraction(
            "api/v0",
            vec![],
            vec![],
            Some(json!({"ecosystem": "typescript"})),
        )),
    }
}
