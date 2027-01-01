//! NuGet dependencies: the resolved NuGet `project.assets.json` graph of a revision's .NET projects, imported from the
//! revision or restored for it with the repository's own `dotnet`.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-nuget` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_nuget::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub use projections_extractor_nuget::{project_files, runs_tools};

pub const ID: &str = "nuget-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "NuGet dependencies",
        description: "Resolved NuGet project.assets.json graph",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "assetsPaths":"Explicit array of restored obj/project.assets.json paths, part of each revision; otherwise each revision is restored",
            "projects":"Array of project files to restore; default every .csproj, .fsproj and .vbproj",
            "dotnet":"The dotnet executable that restores; default dotnet"
        }),
        template_inputs: None,
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"]})),
        detects: &["**/*.csproj", "**/*.fsproj", "**/*.vbproj"],
        ..Descriptor::default()
    }
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named_or(inputs, &["projects"], under(".", &["**/*.csproj", "**/*.fsproj", "**/*.vbproj"]));
    hints.extend(under(
        ".",
        &[
            "**/Directory.Packages.props",
            "**/Directory.Build.props",
            "**/Directory.Build.targets",
            "**/packages.lock.json",
            "**/NuGet.config",
            "**/nuget.config",
            "global.json",
        ],
    ));
    named_or(inputs, &["assetsPaths"], hints)
}

/// What its tools reach over the network with `inputs`: NuGet feeds, for `dotnet restore`, unless it reads restored
/// assets.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    runs_tools(inputs).then_some(
        projections_extractor_sdk::Network::registry("NuGet feeds (dotnet restore)")
            .without_offline_mode(Some("read restored assets with assetsPaths")),
    )
}

/// The default pipeline of the `nuget` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_nuget::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `nuget` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_nuget::script::Script) -> Result<Value> {
    projections_extractor_nuget::script::collect_script(cx, script)
}
