//! Phoenix routes: the route table a Phoenix application's router declares,
//! read without Elixir, Mix or compiling the application.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md):
//! everything it extracts is the public `projections-extractor-phoenix-routing`
//! library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own
//! routing macros on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_phoenix_routing::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "phoenix-routes";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Phoenix routes",
        description: "A Phoenix router: each route's verb, path, controller or LiveView action and pipelines",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "router": "Router file or files; otherwise discovers each application's lib/<app>_web/router.ex",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["lib/*_web/router.ex", "**/lib/*_web/router.ex"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let routers = named(inputs, &["router"]);
    if routers.is_empty() {
        under(".", &["**/lib/*_web/router.ex", "**/lib/*_web/router/**"])
    } else {
        routers
    }
}

/// The default composition of the `phoenix-routing` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
