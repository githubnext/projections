//! Swift public API: the public declarations of a Swift package's modules, with their contract facts, from the
//! compiler's symbol graphs.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! Swift library `ProjectionsSwiftAPI` (`packages/extractors/swift-api`), and its extraction is that library's default
//! composition, run by its program (the package's `swift-public-api` product) as a custom extractor that composes its
//! own conventions on top runs it. This crate describes it, and runs the program with the machine's Swift
//! ([`projections_extractor_swift_runtime`]); a revision without the package or the graphs it reads has no
//! API, which needs no Swift. Reading imported symbol graphs runs none of the repository's code, so it needs no
//! `--trust`; dumping them builds the package, which does.

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor, extraction, repository_path, text};
use projections_extractor_swift_runtime::{Program, SWIFT};
use serde_json::{Value, json};

pub const ID: &str = "swift-public-api";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = true;

/// The extraction schema.
const SCHEMA: &str = "api/v0";

/// The ecosystem the extraction declares, which selects compatibility rules.
const ECOSYSTEM: &str = "swift";

/// The package's manifest, which a revision without it doesn't have.
const MANIFEST: &str = "Package.swift";

/// The built-in's program, which composes `ProjectionsSwiftAPI`'s `defaults`. Interim, as the bridge that runs it is
/// (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
const PROGRAM: Program = Program {
    id: ID,
    schema: SCHEMA,
    validate,
};

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Swift public API",
        description: "Swift compiler symbol graph public declarations",
        schema: SCHEMA,
        renderer: "api",
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "packagePath": "Repository-relative package directory; default \".\"",
            "modules": "Modules to include; default the targets of the package's library products",
            "scratchPath": "Build directory, relative to the package; default a private one per run",
            "swiftPath": "Swift executable; default swift",
            "symbolGraphPath": "Directory of pre-generated *.symbols.json files; otherwise runs swift package dump-symbol-graph"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["Package.swift"],
        ..Descriptor::default()
    }
}

pub fn runs_tools(inputs: &Value) -> bool {
    inputs.get("symbolGraphPath").is_none()
}

/// Whether its program reads the revision's files, with `inputs`: the saved symbol graphs `symbolGraphPath` names. A
/// dump reads the compiler's output, not the revision.
pub fn reads_revision(inputs: &Value) -> bool {
    inputs.get("symbolGraphPath").is_some()
}

/// What its tools reach over the network with `inputs`: building the package resolves its dependencies from their
/// remotes, unless it reads saved symbol graphs.
pub fn network(inputs: &Value) -> Option<projections_extractor_sdk::Network> {
    inputs.get("symbolGraphPath").is_none().then_some(
        projections_extractor_sdk::Network::registry("package dependencies' remotes (swift package dump-symbol-graph)")
            .without_offline_mode(Some("read saved symbol graphs with symbolGraphPath")),
    )
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let symbols = named(inputs, &["symbolGraphPath"]);
    if symbols.is_empty() {
        under_input(inputs, "packagePath", &["**/*.swift"])
    } else {
        symbols
    }
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// Swift that dumps the package's symbol graphs, unless it reads saved ones, and the machine's, which builds and runs
/// its program (one entry when both are `swift`).
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    use projections_extractor_sdk::Program;

    let machine = Program::fixed(
        SWIFT,
        "install Swift 6.4 or newer (https://www.swift.org/install/) on PATH, which builds and runs the built-in's program",
    );
    if inputs.get("symbolGraphPath").is_some() {
        return vec![machine];
    }
    let dumping =
        Program::named(inputs, "swiftPath", SWIFT, "install Swift (https://www.swift.org/install/)").from(inputs["packagePath"].as_str());
    if dumping.program == machine.program {
        return vec![dumping];
    }
    vec![dumping, machine]
}

/// The default composition of the `ProjectionsSwiftAPI` library's stages, run by its program; a revision without the
/// package or the graphs it reads is absent here, as the library finds it, so it needs no Swift.
pub fn collect(cx: &Context) -> Result<Value> {
    if without_subject(cx)? {
        return Ok(extraction(SCHEMA, vec![], vec![], Some(json!({"ecosystem": ECOSYSTEM}))));
    }
    projections_extractor_swift_runtime::run(cx, &PROGRAM)
}

/// Whether the revision lacks what the library reads, when its inputs are valid: the imported graphs' directory
/// (`inputs.symbolGraphPath`, as written), else the package's manifest. Anything else, and any input the library
/// refuses, is the program's to say.
fn without_subject(cx: &Context) -> Result<bool> {
    let inputs = &cx.definition()["inputs"];
    // `packagePath` and `swiftPath` have defaults, which null stands for, as the library reads them.
    let valid = |name: &str| {
        inputs.get(name).is_none_or(|value| {
            (value.is_null() && ["packagePath", "swiftPath"].contains(&name)) || (!value.is_null() && text(value, name).is_ok())
        })
    };
    let modules = inputs.get("modules").is_none_or(|modules| {
        modules
            .as_array()
            .is_some_and(|names| names.iter().all(|name| text(name, "modules").is_ok()))
    });
    let imported = inputs.get("symbolGraphPath").is_some();
    let dumping = ["swiftPath", "scratchPath"].iter().all(|name| imported || valid(name));
    if !valid("packagePath") || !valid("symbolGraphPath") || !modules || !dumping {
        return Ok(false);
    }
    let subject = if imported {
        inputs["symbolGraphPath"].as_str().unwrap_or_default().to_owned()
    } else {
        let package = inputs.get("packagePath").and_then(Value::as_str).unwrap_or(".");
        let Ok(package) = repository_path(package) else {
            return Ok(false);
        };
        if package.is_empty() {
            MANIFEST.to_owned()
        } else {
            format!("{package}/{MANIFEST}")
        }
    };
    // The subject, as the library checks it: when it exists, the program reads it and says the extraction is present.
    Ok(!cx.subject_exists(&subject)?)
}

/// That every declaration has its signature, as `api/v0` requires.
fn validate(value: &Value) -> Result<()> {
    let entities = value["entities"].as_array().into_iter().flatten();
    anyhow::ensure!(
        entities.into_iter().all(|entity| entity["data"]["signature"].is_string()),
        "Every Swift API declaration must have `data.signature`"
    );
    Ok(())
}
