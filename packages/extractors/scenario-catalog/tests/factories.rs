//! The factories work as the inputs do: a pipeline made by hand from the options the definition's inputs give reads the
//! documents the definition does, and the files stage takes its options when it's made.

use projections_extractor_scenario_catalog::{Options, Pipeline, defaults, documents, entities, extract, files, options};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> String {
    let definition = json!({"id": "scenarios", "extractor": "renderer-scenarios", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    match testing::extract(&cx, |cx| extract(cx, compose)) {
        Ok(extraction) => extraction.to_string(),
        Err(error) => format!("{error:#}"),
    }
}

#[test]
fn a_pipeline_made_by_hand_reads_the_documents_the_inputs_select() {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [("a/scenarios.json", "{\"format\": \"other\"}"), ("b/scenarios.json", "not json")] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for inputs in [json!({}), json!({"include": ["a/**"]}), json!({"exclude": ["b/**"]})] {
        let declared = run(root.path(), inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        let by_hand = Pipeline::from(vec![files(given), documents(), entities()]);
        assert_eq!(run(root.path(), json!({}), |_| by_hand), declared, "{inputs}");
    }
}

#[test]
fn the_default_options_are_an_empty_definitions() {
    let empty = options(&json!({"inputs": {}})).unwrap();
    assert_eq!(format!("{:?}", Options::default()), format!("{empty:?}"));
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("a")).unwrap();
    fs::write(root.path().join("a/scenarios.json"), "{\"format\": \"other\"}").unwrap();
    let declared = run(root.path(), json!({}), defaults);
    assert_eq!(run(root.path(), json!({}), |_| defaults(&Options::default())), declared);
}
