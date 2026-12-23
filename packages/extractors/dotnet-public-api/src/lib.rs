//! Roslyn/.NET effective public API, compiled with the project's own SDK.
//!
//! Shares the .NET helper in `../dotnet-support`.

use anyhow::{Result, ensure};
use projections_extractor_dotnet_support::Contract;
use projections_extractor_sdk::{Context, Descriptor, Trust, array};
use serde_json::{Value, json};

pub const ID: &str = "dotnet-public-api";

const CONTRACT: Contract = Contract {
    id: ID,
    schema: "api/v0",
    composition: false,
    validate,
};

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: ".NET public API",
        description: "Roslyn/.NET effective public API",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({"project":"Project path to compile","dotnet":"The dotnet executable path, not a shell command; default dotnet on PATH","snapshot":"Pre-exported graph-backed API state","framework":"Target framework","configuration":"Build configuration; default Release"}),
        template_inputs: Some(json!({"project":"src/App/App.csproj"})),
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"]})),
        detects: &["**/*.csproj"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    projections_extractor_dotnet_support::requires_trust(inputs)
}

/// What its tools reach over the network with `inputs`: NuGet feeds, which `dotnet build` (and the helper's own
/// build) restores from, unless it reads a snapshot.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    requires_trust(inputs).then_some(
        projections_extractor_sdk::Network::registry("NuGet feeds (dotnet build)").without_offline_mode(Some(
            "set inputs.snapshot to a previously exported extraction that each revision commits; reading it runs nothing",
        )),
    )
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let snapshot = named(inputs, &["snapshot"]);
    if !snapshot.is_empty() {
        return snapshot;
    }
    let directory = path(inputs, "project").map_or_else(|| ".".to_owned(), |project| parent(&project));
    let mut hints = under(&directory, &["**/*.cs", "**/*.csproj"]);
    hints.extend(under(".", &["**/Directory.Build.props", "**/Directory.Packages.props"]));
    hints
}

pub fn collect(cx: &Context) -> Result<Value> {
    projections_extractor_dotnet_support::collect(cx, &CONTRACT)
}

fn validate(value: &Value) -> Result<()> {
    for node in array(&value["entities"], "entities")? {
        ensure!(
            node["data"]["signature"].is_string(),
            "Every .NET API node must have `data.signature`"
        );
    }
    Ok(())
}
