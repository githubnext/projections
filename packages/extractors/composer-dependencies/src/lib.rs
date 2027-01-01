//! The packages a repository's Composer projects need: every `composer.json` (a monorepo's packages too) and the
//! `composer.lock` beside it, read from the revision's files, with no PHP, no Composer and no network.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-composer` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_composer::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub const ID: &str = "composer-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Composer dependencies",
        description: "The packages each composer.json requires and its composer.lock locks, with a monorepo's own packages linked through path repositories and replace",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "root": "Repository-relative directory whose composer.json files (its own and those below it) are the projects; default \".\"",
            "exclude": "Globs, relative to root, of composer.json files that aren't projects, besides those under vendor, node_modules and test fixture directories"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["composer.json", "**/composer.json"],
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

    under_input(inputs, "root", &["**/composer.json", "**/composer.lock"])
}

/// The default pipeline of the `composer` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_composer::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `composer` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_composer::script::Script) -> Result<Value> {
    projections_extractor_composer::script::collect_script(cx, script)
}
