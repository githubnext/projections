//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_cargo_packages::{Metadata, Pipeline, extract, graph, metadata, options, packages, resolve};
use projections_extractor_sdk::testing;
use serde_json::json;
use std::path::Path;

#[test]
fn the_metadata_stage_rejects_what_the_inputs_reject() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "deps", "extractor": "cargo-dependencies", "inputs": {"metadataPath": "metadata.json"}});
    let resolved = |manifest: &str, cargo: &str| Metadata::Resolved {
        manifest: manifest.into(),
        cargo: cargo.into(),
    };
    for (given, inputs) in [
        (Metadata::Imported(String::new()), json!({"metadataPath": ""})),
        (resolved(" ", "cargo"), json!({"manifestPath": " "})),
        (resolved("Cargo.toml", ""), json!({"cargoPath": ""})),
        (
            resolved("nope/Cargo.toml", "car\0go"),
            json!({"manifestPath": "nope/Cargo.toml", "cargoPath": "car\0go"}),
        ),
    ] {
        let cx = testing::trusted(root, definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![metadata(given), packages(), graph()]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn resolve_rejects_what_the_inputs_reject_before_it_runs_cargo() {
    // A program that isn't installed: running it would fail otherwise.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cx = testing::trusted(root, json!({"id": "deps", "extractor": "cargo-dependencies", "inputs": {}})).with_files(vec![]);
    for (manifest, cargo) in [
        ("", "cargo-not-installed"),
        (" ", "cargo-not-installed"),
        ("Ca\0rgo.toml", "cargo-not-installed"),
        ("Cargo.toml", ""),
        ("Cargo.toml", " "),
        ("Cargo.toml", "car\0go"),
    ] {
        let inputs = json!({"manifestPath": manifest, "cargoPath": cargo});
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(
            format!("{:#}", resolve(&cx, Path::new(manifest), cargo).unwrap_err()),
            input,
            "{inputs}"
        );
    }
}
