//! NestJS routes: the routes a NestJS application's controllers declare, read from their TypeScript source without
//! Node, the TypeScript compiler, the repository's `node_modules` or running the application.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-nestjs-routing` library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_nestjs_routing::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "nestjs-routes";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "NestJS routes",
        description: "A NestJS application's controllers: each route's method, path, controller handler, version and guards",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "sources": "TypeScript files, folders or globs to read; otherwise every .ts file outside node_modules, build output and tests",
            "globalPrefix": "The global prefix every route has, in place of what setGlobalPrefix sets (\"\" for none); otherwise read from each application's setGlobalPrefix call",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &[
            "*.controller.ts",
            "**/*.controller.ts",
            "*.controller.mts",
            "**/*.controller.mts",
            "*.controller.cts",
            "**/*.controller.cts",
        ],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let sources = globs(inputs, &["sources"]);
    if sources.is_empty() {
        under(".", &["**/*.ts", "**/*.mts", "**/*.cts"])
    } else {
        sources
    }
}

/// The default pipeline of the `nestjs-routing` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
