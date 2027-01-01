//! Node workspace package graph with declared ranges and lockfile resolutions, read the way npm, pnpm, Yarn and Bun
//! read them: the default pipeline of the [`projections_extractor_node_workspace`] library's stages.

use anyhow::Result;
use projections_extractor_node_workspace::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub use projections_extractor_node_workspace::{Manager, unchosen_package_manager, unsupported_lockfile};

pub const ID: &str = "workspace-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Workspace dependencies",
        description: "Node workspace packages, declared dependency ranges and lockfile resolutions for npm, pnpm, Yarn and Bun",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({"root":"Repository-relative workspace root; default \".\"","packageManager":"npm, pnpm, yarn or bun; default from package.json packageManager or the lockfile present"}),
        template_inputs: None,
        template_execution: None,
        detects: &["package.json"],
        ..Descriptor::default()
    }
}

pub fn runs_tools(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    under_input(
        inputs,
        "root",
        &[
            "**/package.json",
            "package-lock.json",
            "npm-shrinkwrap.json",
            "pnpm-lock.yaml",
            "pnpm-workspace.yaml",
            "yarn.lock",
            ".yarnrc.yml",
            "bun.lock",
            "bun.lockb",
            ".npmrc",
            "bunfig.toml",
        ],
    )
}

pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_node_workspace::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `node-workspace` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_node_workspace::script::Script) -> Result<Value> {
    projections_extractor_node_workspace::script::collect_script(cx, script)
}
