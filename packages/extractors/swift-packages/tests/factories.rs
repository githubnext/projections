//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read,
//! and rejects what they reject.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_swift_packages::{
    Mode, Options, Pipeline, defaults, extract, graph, limitations_stage, options, packages, pins, read,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The built-in's Harbor fixture: a package, a local package it depends on, and its `Package.resolved`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../swift-package-dependencies/tests/fixtures")
        .canonicalize()
        .unwrap()
}

fn run(pipeline: Pipeline) -> anyhow::Result<Value> {
    let root = fixtures();
    let definition = json!({"id": "swift", "extractor": "swift-package-dependencies", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(root: &str, mode: Mode) -> Pipeline {
    Pipeline::from(vec![packages(root.into(), mode), pins(root.into()), graph(), limitations_stage()])
}

#[test]
fn the_packages_and_pins_stages_normalize_their_root_as_inputs_root_is() {
    let options = Options {
        root: "harbor".into(),
        ..Options::default()
    };
    let built_in = run(defaults(&options)).unwrap();
    assert!(built_in["metadata"]["resolved"].is_string(), "{built_in}");
    for root in ["./harbor", "harbor/", "./harbor/."] {
        assert_eq!(run(by_hand(root, Mode::Static)).unwrap(), built_in, "{root}");
    }
}

#[test]
fn the_packages_stage_rejects_what_the_inputs_reject() {
    for (root, mode, inputs) in [
        ("", Mode::Static, json!({"root": ""})),
        ("../elsewhere", Mode::Static, json!({"root": "../elsewhere"})),
        (
            "harbor",
            Mode::Imported(" ".into()),
            json!({"root": "harbor", "manifestJsonPath": " "}),
        ),
        (
            "nope",
            Mode::DumpPackage { swift: String::new() },
            json!({"root": "nope", "manifest": "dump-package", "swiftPath": ""}),
        ),
    ] {
        let failure = run(by_hand(root, mode)).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

fn context() -> projections_extractor_sdk::Context {
    let root = fixtures();
    let definition = json!({"id": "swift", "extractor": "swift-package-dependencies", "inputs": {}});
    testing::context(&root, definition).with_files(repository_files(&root).unwrap())
}

#[test]
fn read_rejects_what_the_inputs_reject_before_it_reads_anything() {
    let cx = context();
    for (root, mode, inputs) in [
        ("", Mode::Static, json!({"root": ""})),
        (" ", Mode::Static, json!({"root": " "})),
        ("../elsewhere", Mode::Static, json!({"root": "../elsewhere"})),
        (
            "harbor",
            Mode::Imported(" ".into()),
            json!({"root": "harbor", "manifestJsonPath": " "}),
        ),
        (
            "nope",
            Mode::DumpPackage { swift: String::new() },
            json!({"root": "nope", "manifest": "dump-package", "swiftPath": ""}),
        ),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(format!("{:#}", read(&cx, root, &mode).unwrap_err()), input, "{inputs}");
    }
}

#[test]
fn read_normalizes_its_root_as_inputs_root_is() {
    let cx = context();
    let described = |root: &str| -> Vec<(String, Value)> {
        let packages = read(&cx, root, &Mode::Static).unwrap();
        packages
            .iter()
            .map(|package| (package.place().to_owned(), package.describe()))
            .collect()
    };
    let built_in = described("harbor");
    assert!(!built_in.is_empty());
    for root in ["./harbor", "harbor/", "./harbor/.", "harbor//"] {
        assert_eq!(described(root), built_in, "{root}");
    }
}
