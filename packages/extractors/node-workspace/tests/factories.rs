//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_node_workspace::{Options, Pipeline, defaults, extract, graph, lockfile, options, workspace};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "deps", "extractor": "workspace-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(root: &str) -> Pipeline {
    Pipeline::from(vec![workspace(root.into(), None), lockfile(), graph()])
}

#[test]
fn the_workspace_stage_normalizes_its_root_as_inputs_root_is() {
    let directory = tempfile::tempdir().unwrap();
    for (path, manifest) in [
        (
            "web/package.json",
            json!({"name": "web", "private": true, "workspaces": ["packages/*"]}),
        ),
        ("web/packages/ui/package.json", json!({"name": "@web/ui", "version": "1.0.0"})),
    ] {
        let path = directory.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, manifest.to_string()).unwrap();
    }
    let options = Options {
        root: "web".into(),
        package_manager: None,
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert_eq!(built_in["presence"], "present", "{built_in}");
    for root in ["./web", "web/", "./web/."] {
        assert_eq!(run(directory.path(), by_hand(root)).unwrap(), built_in, "{root}");
    }
}

#[test]
fn the_workspace_stage_rejects_what_inputs_root_rejects() {
    let directory = tempfile::tempdir().unwrap();
    for root in ["", "../elsewhere"] {
        let failure = run(directory.path(), by_hand(root)).unwrap_err();
        let input = options(&json!({"inputs": {"root": root}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{root}");
    }
}

#[test]
fn the_workspace_stage_checks_its_package_manager_as_inputs_package_manager_is() {
    let directory = tempfile::tempdir().unwrap();
    for name in ["", " ", "p\0npm"] {
        let by_hand = Pipeline::from(vec![workspace(".".into(), Some(name.into())), lockfile(), graph()]);
        let failure = run(directory.path(), by_hand).expect_err(name);
        let input = options(&json!({"inputs": {"packageManager": name}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{name:?}");
    }
}
