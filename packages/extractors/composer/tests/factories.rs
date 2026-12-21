//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_composer::{Options, Pipeline, defaults, extract, graph_stage, lockfiles, options, projects};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "php", "extractor": "composer-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(root: &str, exclude: &[&str]) -> Pipeline {
    let exclude = exclude.iter().map(|glob| (*glob).to_owned()).collect();
    Pipeline::from(vec![projects(root.into(), exclude), lockfiles(), graph_stage()])
}

#[test]
fn the_projects_stage_normalizes_its_root_as_inputs_root_is() {
    let directory = tempfile::tempdir().unwrap();
    for (path, name) in [("apps/shop", "acme/shop"), ("apps/shop/legacy", "acme/legacy"), ("lib", "acme/lib")] {
        let path = directory.path().join(path);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("composer.json"),
            json!({"name": name, "require": {"php": ">=8.2"}}).to_string(),
        )
        .unwrap();
    }
    let options = Options {
        root: "apps/shop".into(),
        exclude: vec!["legacy/**".into()],
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert_eq!(built_in["entities"].as_array().unwrap().len(), 1, "{built_in}");
    for root in ["./apps/shop", "apps/./shop/", "apps/shop"] {
        assert_eq!(run(directory.path(), by_hand(root, &["legacy/**"])).unwrap(), built_in, "{root}");
    }
}

#[test]
fn the_projects_stage_rejects_what_the_inputs_reject() {
    let directory = tempfile::tempdir().unwrap();
    for (root, exclude, inputs) in [
        ("", vec![], json!({"root": ""})),
        ("../elsewhere", vec![], json!({"root": "../elsewhere"})),
        (".", vec![""], json!({"exclude": [""]})),
    ] {
        let failure = run(directory.path(), by_hand(root, &exclude)).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
