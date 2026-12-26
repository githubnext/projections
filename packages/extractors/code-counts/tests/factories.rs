//! The factories work as the inputs do: a pipeline made by hand from the options the definition's inputs give reads the
//! revision as the definition does, and the files stage takes its options when it's made.

use projections_extractor_code_counts::{Options, Pipeline, counts, defaults, entities, extract, files, languages, options};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let definition = json!({"id": "statistics", "extractor": "code-statistics", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

#[test]
fn a_pipeline_made_by_hand_counts_as_the_inputs_say() {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("src/main.rs", "fn main() {}\n"),
        ("src/main_test.rs", "#[test]\nfn t() {}\n"),
        ("lib.inc", "<?php echo 1;\n"),
        ("vendor/x.js", "var x = 1;\n"),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for inputs in [
        json!({}),
        json!({"languages": {".inc": "PHP"}, "defaultExcludes": false, "tests": []}),
        json!({"include": ["src/**"], "exclude": ["**/*_test.rs"]}),
    ] {
        let declared = run(root.path(), inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        let by_hand = Pipeline::from(vec![files(given), counts(), languages(), entities()]);
        assert_eq!(run(root.path(), json!({}), |_| by_hand), declared, "{inputs}");
    }
}

#[test]
fn the_default_options_are_an_empty_definitions() {
    let empty = options(&json!({"inputs": {}})).unwrap();
    assert_eq!(format!("{:?}", Options::default()), format!("{empty:?}"));
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("src/main.rs", "fn main() {}\n"),
        ("src/main_test.rs", "#[test]\nfn t() {}\n"),
        ("vendor/x.js", "var x = 1;\n"),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let declared = run(root.path(), json!({}), defaults);
    assert_eq!(run(root.path(), json!({}), |_| defaults(&Options::default())), declared);
}
