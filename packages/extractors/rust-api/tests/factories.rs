//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, before they read
//! anything, and a pipeline made by hand from the options the definition gives imports the rustdoc JSON as it does.

use projections_extractor_rust_api::{Build, Options, Pipeline, declarations, defaults, extract, options, rustdoc, rustdoc_stage};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "api", "extractor": "rust-public-api", "inputs": inputs});
    let cx = testing::trusted(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn by_hand(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        rustdoc_stage(options.rustdoc_json.clone(), options.build.clone()),
        declarations(),
    ])
}

#[test]
fn the_stage_and_rustdoc_reject_what_the_inputs_reject_before_reading_anything() {
    // A revision without the manifest, which the stage returns early for, still checks them.
    let empty = tempfile::tempdir().unwrap();
    let build = |change: fn(&mut Build)| {
        let mut build = Build::default();
        change(&mut build);
        Options { rustdoc_json: None, build }
    };
    for (given, inputs) in [
        (
            Options {
                rustdoc_json: Some(" ".into()),
                ..Options::default()
            },
            json!({"rustdocJson": " "}),
        ),
        (build(|build| build.manifest_path = String::new()), json!({"manifestPath": ""})),
        (build(|build| build.package = Some(String::new())), json!({"package": ""})),
        (
            build(|build| build.features = vec!["serde".into(), String::new()]),
            json!({"features": ["serde", ""]}),
        ),
        (
            build(|build| build.toolchain = Some("-nightly".into())),
            json!({"toolchain": "-nightly"}),
        ),
        (
            build(|build| build.rustdocflags = Some(vec![String::new()])),
            json!({"rustdocflags": [""]}),
        ),
        (build(|build| build.cargo_path = " ".into()), json!({"cargoPath": " "})),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(run(empty.path(), json!({}), |_| by_hand(&given)).unwrap_err(), input, "{inputs}");
    }
    let definition = json!({"id": "api", "extractor": "rust-public-api", "inputs": {}});
    let cx = testing::trusted(empty.path(), definition).with_files(vec![]);
    let given = Build {
        toolchain: Some("a/b".into()),
        ..Build::default()
    };
    let input = format!("{:#}", options(&json!({"inputs": {"toolchain": "a/b"}})).unwrap_err());
    assert_eq!(format!("{:#}", rustdoc(&cx, &given).err().unwrap()), input);
}

#[test]
fn a_pipeline_made_by_hand_imports_the_rustdoc_json_as_the_definition_does() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rust-public-api/tests/fixtures");
    for inputs in [
        json!({"rustdocJson": "minimal.json"}),
        json!({"rustdocJson": "./rustdoc/impl-targets.json"}),
        json!({"rustdocJson": "missing.json"}),
        json!({"manifestPath": "missing/Cargo.toml"}),
    ] {
        let declared = run(&fixtures, inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(run(&fixtures, json!({}), |_| by_hand(&given)), declared, "{inputs}");
    }
}
