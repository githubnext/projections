//! The Rust side of swift-public-api: what it says it needs, and a revision without the package or the graphs it
//! reads, which needs no Swift. Its library's own tests, its goldens among them, are Swift's
//! (`packages/extractors/swift-api/Tests`); with Swift 6.4 or newer on PATH, the program runs here too, through the
//! bridge, and writes the goldens byte for byte.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use projections_extractor_sdk::{Context, repository_files, testing};
use projections_extractor_swift_public_api::{collect, programs, requires_trust};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The golden `name` in the fixtures, as `testing::golden` writes one.
fn golden(name: &str) -> String {
    fs::read_to_string(fixtures().join("goldens").join(name)).unwrap()
}

/// The extraction of the compatibility fixture with `inputs`, as the runner gives it: with this process's `PATH`, where
/// the machine's Swift is, and tools that run.
fn extract(inputs: Value) -> anyhow::Result<Value> {
    extract_with(inputs, &std::env::var("PATH").unwrap_or_default())
}

/// The extraction of the compatibility fixture with `inputs`, with `path` as its `PATH`.
fn extract_with(inputs: Value, path: &str) -> anyhow::Result<Value> {
    let root = fixtures().join("compatibility").canonicalize().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": inputs});
    let mut request = testing::request(&root, definition, false);
    if cfg!(windows) {
        // The runner gives swift-public-api its copy with no links in it on Windows; the fixture holds none.
        request["repository"]["linkFree"] = json!({"root": root});
    }
    let cx = Context::new("swift-public-api", request)
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_owned())]))
        .with_files(repository_files(&root).unwrap());
    testing::extract(&cx, collect)
}

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

#[test]
fn a_revision_without_the_graphs_or_the_package_needs_no_swift() {
    let missing = extract(json!({"symbolGraphPath": "exported.symbols"})).unwrap();
    assert_eq!(pretty(&missing), golden("graphs-missing.json"));
    let manifest = extract(json!({"packagePath": "Packages/Ledger"})).unwrap();
    assert_eq!(pretty(&manifest), golden("manifest-missing.json"));
    // Null stands for a defaulted input's default: the revision's root, which holds no package, so no Swift runs.
    let defaulted = extract_with(json!({"packagePath": null, "swiftPath": null}), "").unwrap();
    assert_eq!(defaulted["presence"], "absent");
    assert_eq!(defaulted["missingInputs"], json!(["Package.swift"]));
}

#[test]
fn importing_symbol_graphs_needs_no_trust_and_the_machines_swift() {
    assert!(!requires_trust(&json!({"symbolGraphPath": "graphs"})));
    assert!(requires_trust(&json!({})));
    let names = |inputs: Value| -> Vec<String> { programs(&inputs).into_iter().map(|program| program.program).collect() };
    assert_eq!(names(json!({"symbolGraphPath": "graphs"})), ["swift"]);
    assert_eq!(names(json!({})), ["swift"]);
    assert_eq!(
        names(json!({"swiftPath": "/opt/swift/bin/swift"})),
        ["/opt/swift/bin/swift", "swift"]
    );
}

/// Whether Swift 6.4 or newer, which builds the program, is on PATH.
fn swift() -> bool {
    let Ok(output) = Command::new("swift").arg("--version").output() else {
        return false;
    };
    let said = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    let Some((_, rest)) = said.split_once("Swift version ") else {
        return false;
    };
    let mut parts = rest.split(|character: char| !character.is_ascii_digit());
    let mut number = || parts.next().and_then(|part| part.parse::<u64>().ok());
    output.status.success() && (number(), number()) >= (Some(6), Some(4))
}

#[test]
fn the_program_writes_the_goldens_through_the_bridge() {
    if !swift() {
        eprintln!("skipped: no Swift 6.4 or newer on PATH");
        return;
    }
    for (inputs, name) in [
        (json!({"symbolGraphPath": "after.symbols"}), "after.json"),
        (
            json!({"symbolGraphPath": "before.symbols", "modules": ["Ledger"]}),
            "before-ledger.json",
        ),
        (
            json!({"symbolGraphPath": "after.symbols", "modules": ["Missing"]}),
            "after-unknown-module.json",
        ),
    ] {
        let extraction = extract(inputs).unwrap();
        assert_eq!(pretty(&extraction), golden(name), "{name}");
    }
}
