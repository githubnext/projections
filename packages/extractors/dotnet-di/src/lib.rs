//! Executed .NET service registrations and the constructor graph they compose,
//! read from the application's host or an explicit factory.
//!
//! The built-in is composable (see docs/design/decomposable-built-ins.md):
//! everything it extracts is the public `projections-extractor-dotnet-services`
//! library, and its extraction is that library's default composition,
//! `collect(cx, defaults())`, as a custom extractor that composes its own
//! conventions on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_dotnet_services::{SCHEMA, collect as compose, defaults};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_dotnet_services::{VOCABULARY, host_setting};

pub const ID: &str = projections_extractor_dotnet_services::EXTRACTOR;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: ".NET dependency injection",
        description: "Executed .NET service registrations and the constructor graph they compose",
        schema: SCHEMA,
        renderer: "dependency-injection",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "project": "Application project path",
            "assembly": "Application assembly; default the project's build output",
            "factoryType": "Optional factory type full name; default the application's host",
            "factoryMethod": "Optional static factory method",
            "environment": "Context environment; default Development",
            "appConfiguration": "Object of placeholder configuration values (key to string) the application requires to build its host, which is never started; the lowest-priority configuration source, so the application's own settings win",
            "dotnet": "The dotnet executable path, not a shell command; default dotnet on PATH",
            "snapshot": "Pre-exported DI state",
        }),
        template_inputs: Some(json!({"project":"src/App/App.csproj"})),
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"]})),
        detects: &["**/Program.cs", "**/Startup.cs"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    projections_extractor_dotnet_services::requires_trust(inputs)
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
    let directory = path(inputs, "project").map_or_else(|| ".".to_owned(), |project| parent(&project));
    let mut hints = under(&directory, &["**/*.cs", "**/*.csproj", "**/appsettings*.json"]);
    hints.extend(under(".", &["**/Directory.Build.props", "**/Directory.Packages.props"]));
    hints
}

/// The default composition of the `dotnet-services` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    compose(cx, defaults())
}
