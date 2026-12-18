//! Ecto schema: the tables, columns, keys and associations an Elixir
//! application's Ecto schema modules declare, with the indexes and check
//! constraints its migrations leave, read without Elixir, Mix or a database.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md):
//! everything it extracts is the public `projections-extractor-ecto` library,
//! and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own
//! schema macros on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_ecto::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "ecto-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Ecto schema",
        description: "Ecto schema modules: tables, fields, keys, associations and embeds, with the indexes and check constraints migrations add",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "paths": "Directories or files to read schema modules from; otherwise every lib directory's .ex files",
            "migrations": "Migration directories, or false to read none; otherwise every priv/<repo>/migrations",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["lib/**/*.ex", "**/lib/**/*.ex"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named(inputs, &["paths"]);
    if hints.is_empty() {
        hints = under(".", &["**/lib/**/*.ex"]);
    }
    match &inputs["migrations"] {
        Value::Bool(false) => {}
        Value::Null | Value::Bool(true) => hints.extend(under(".", &["**/priv/*/migrations/**"])),
        _ => hints.extend(named(inputs, &["migrations"])),
    }
    hints
}

/// The default composition of the `ecto` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
