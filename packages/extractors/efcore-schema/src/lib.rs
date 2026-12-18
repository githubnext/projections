//! Effective EF Core model from the application's `DbContext`, found the way
//! `dotnet ef` finds it, or from an explicit factory.
//!
//! The built-in is composable (see docs/design/decomposable-built-ins.md):
//! everything it extracts is the public `projections-extractor-efcore`
//! library, and its extraction is that library's default composition,
//! `collect(cx, defaults())`, as a custom extractor that composes its own
//! conventions on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_efcore::{SCHEMA, collect as compose, defaults};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "efcore-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "EF Core schema",
        description: "Effective EF Core model",
        schema: SCHEMA,
        renderer: "database",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "project": "Application project path",
            "assembly": "Assembly path; default the project's build output",
            "context": "DbContext type when there are several",
            "factoryType": "Optional factory type; default design-time factories or the application's host",
            "factoryMethod": "Optional static factory method",
            "environment": "Context environment; default Development",
            "dotnet": "The dotnet executable path, not a shell command; default dotnet on PATH",
            "snapshot": "Pre-exported effective schema",
        }),
        template_inputs: Some(json!({"project":"src/App/App.csproj"})),
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"]})),
        detects: &["**/*.cs"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    projections_extractor_efcore::requires_trust(inputs)
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let snapshot = named(inputs, &["snapshot"]);
    if !snapshot.is_empty() {
        return snapshot;
    }
    // Without a project to build, it reads the assembly the inputs name.
    if inputs.get("project").is_none() {
        let assembly = named(inputs, &["assembly"]);
        if !assembly.is_empty() {
            return assembly;
        }
    }
    // Its model is the context's, built from entities that often live in other projects than the application's, so
    // the hints follow EF Core's conventions across the project rather than the application's directory.
    under(
        ".",
        &[
            "**/Migrations/**",
            "**/*DbContext*.cs",
            "**/*Context.cs",
            "**/*Configuration.cs",
            "**/*Configurations/**",
            "**/Entities/**",
            "**/Models/**",
            "**/Domain/**",
            "**/Data/**",
            "**/*.csproj",
            "**/Directory.Build.props",
            "**/Directory.Packages.props",
        ],
    )
}

/// The default composition of the `efcore` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    compose(cx, defaults())
}
