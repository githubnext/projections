//! Executed .NET service registrations and the constructor graph they compose,
//! read from the application's host or an explicit factory.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md):
//! everything it extracts is the public `GitHubNext.Projections.Extractors.DotnetServices`
//! library (`packages/extractors/sdk-dotnet`), and its extraction is that library's
//! default composition, `DotnetDi.Main()`, as a custom extractor that composes its own
//! conventions on top runs it. This crate only describes it and runs its prebuilt
//! program. Shares the .NET helper in `../dotnet-support`.

use anyhow::Result;
use projections_extractor_dotnet_support::Contract;
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "dotnet-di";

/// The schema of its extraction.
const SCHEMA: &str = "architecture/v0";

/// The vocabulary every extraction declares, defined in `docs/models/dependency-injection-model.md`.
pub const VOCABULARY: &str = "dependency-injection/v0";

const CONTRACT: Contract = Contract {
    id: ID,
    schema: SCHEMA,
    composition: true,
    validate: |_| Ok(()),
};

/// Host settings a configuration key of the same name would change (case-insensitively), which `inputs.appConfiguration`
/// refuses: the library's `DotnetDi.HostSettings`, which explore needs before any program runs.
const HOST_SETTINGS: [&str; 15] = [
    "applicationName",
    "captureStartupErrors",
    "contentRoot",
    "detailedErrors",
    "environment",
    "hostingStartupAssemblies",
    "hostingStartupExcludeAssemblies",
    "http_ports",
    "https_ports",
    "preventHostingStartup",
    "shutdownTimeoutSeconds",
    "startupAssembly",
    "suppressStatusMessages",
    "urls",
    "webroot",
];

/// Whether a configuration key is a host setting, which `inputs.appConfiguration` refuses.
pub fn host_setting(key: &str) -> bool {
    HOST_SETTINGS.iter().any(|setting| setting.eq_ignore_ascii_case(key))
}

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
    projections_extractor_dotnet_support::requires_trust(inputs)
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

/// The built-in's program (`packages/extractors/sdk-dotnet/cmd/dotnet-di`), which composes
/// `GitHubNext.Projections.Extractors.DotnetServices`'s `DotnetDi.Defaults`. Interim, as the bridge that runs it is
/// (`.decisions/0036-dotnet-extractors-bundled-until-nuget.md`).
const PROGRAM: &str = "Projections.DotnetDi.dll";

/// The extraction its program draws, or a pre-exported snapshot as it is, each declaring the vocabulary.
pub fn collect(cx: &Context) -> Result<Value> {
    let mut extraction = projections_extractor_dotnet_support::program(cx, &CONTRACT, PROGRAM)?;
    extraction["vocabularies"] = json!([VOCABULARY]);
    Ok(extraction)
}
