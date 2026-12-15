//! The Aspire app model: the resources an AppHost declares and how they depend on each other, read from its C# source
//! without the .NET SDK. The built-in is the default composition of the [`projections_extractor_aspire`] library's
//! passes.

use anyhow::Result;
use projections_extractor_aspire::{defaults, extract};
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Trust};
use serde_json::{Value, json};

pub use projections_extractor_aspire::{declares_app_host, scope};

pub const ID: &str = "aspire-app-model";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Aspire app model",
        description: "The resources an Aspire AppHost declares (projects, containers, executables, databases, caches, brokers and parameters) with their references and waits, read from its C# source",
        schema: "architecture/v0",
        renderer: "architecture",
        trust: Trust::None,
        access: Access::Files,
        determinism: Determinism::Pure,
        inputs: json!({
            "include": "Array of globs selecting the C# files to read; default every .cs file. A file that calls DistributedApplication.CreateBuilder is an AppHost",
            "exclude": "Array of globs to skip, in addition to bin and obj directories",
            "includeTests": "Set true to read AppHosts in test projects too (a project that sets IsTestProject or references a test SDK or framework, or a tests directory); by default they are skipped"
        }),
        template_inputs: None,
        template_execution: None,
        // Explore proposes it only for a file that calls DistributedApplication.CreateBuilder.
        detects: &["**/AppHost.cs", "**/apphost.cs", "**/Program.cs"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let include = globs(inputs, &["include"]);
    if !include.is_empty() {
        return include;
    }
    under(
        ".",
        &["**/*AppHost*/**", "**/AppHost.cs", "**/apphost.cs", "**/Program.cs", "**/*.csproj"],
    )
}

pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
