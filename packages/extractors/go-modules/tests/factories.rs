//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read,
//! and rejects what they reject.

use projections_extractor_go_modules::{Options, Pipeline, defaults, extract, graph, manifest, options, requirements};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "go", "extractor": "go-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(module: &str) -> Pipeline {
    Pipeline::from(vec![manifest(module.into()), requirements(), graph()])
}

#[test]
fn the_manifest_stage_normalizes_its_module_as_inputs_module_is() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir_all(directory.path().join("tools/cli")).unwrap();
    let manifest = "module example.com/cli\n\ngo 1.22\n\nrequire github.com/spf13/cobra v1.8.0\n";
    fs::write(directory.path().join("tools/cli/go.mod"), manifest).unwrap();
    let options = Options {
        module: "tools/cli".into(),
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert!(built_in.to_string().contains("cobra"), "{built_in}");
    for module in ["./tools/cli", "tools/./cli/", "tools/cli"] {
        assert_eq!(run(directory.path(), by_hand(module)).unwrap(), built_in, "{module}");
    }
}

#[test]
fn the_manifest_stage_rejects_what_inputs_module_rejects() {
    let directory = tempfile::tempdir().unwrap();
    for module in ["", " ", "../elsewhere"] {
        let failure = run(directory.path(), by_hand(module)).expect_err(module);
        let input = options(&json!({"inputs": {"module": module}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{module:?}");
    }
}
