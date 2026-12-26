//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, read selections
//! and name tables as `inputs.sources` and `inputs.naming` do, and decide presence as a definition does.

use projections_extractor_jpa::{Naming, Options, Pipeline, defaults, entities_stage, extract, files, options, schema_stage, select};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const OWNER: &str = "package com.example;\n\nimport jakarta.persistence.*;\n\n@Entity\npublic class PetOwner {\n    @Id Long id;\n    String firstName;\n}\n";

fn shop() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("src/main/java/com/example/PetOwner.java");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, OWNER).unwrap();
    root
}

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "schema", "extractor": "jpa-schema", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_files_stage_and_select_reject_what_the_inputs_reject() {
    let root = shop();
    for (sources, exclude, inputs) in [
        (Some(list(&[])), list(&[]), json!({"sources": []})),
        (Some(list(&[""])), list(&[]), json!({"sources": ""})),
        (Some(list(&["src", " "])), list(&[]), json!({"sources": ["src", " "]})),
        (None, list(&["**/billing/**", ""]), json!({"exclude": ["**/billing/**", ""]})),
        (Some(list(&[])), list(&[""]), json!({"sources": [], "exclude": [""]})),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        let by_hand = Pipeline::from(vec![
            files(sources.clone(), exclude.clone()),
            schema_stage(Naming::jpa()),
            entities_stage(),
        ]);
        let failure = run(root.path(), json!({}), |_| by_hand).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), input, "{inputs}");
        let definition = json!({"id": "schema", "extractor": "jpa-schema", "inputs": {}});
        let cx = testing::context(root.path(), definition).with_files(vec![]);
        let helper = select(&cx, &[], sources.as_deref(), &exclude).expect_err(&inputs.to_string());
        assert_eq!(format!("{helper:#}"), input, "{inputs}");
    }
}

#[test]
fn the_factories_read_and_name_as_the_inputs_do() {
    let root = shop();
    for inputs in [
        json!({"sources": "./src/main/java/", "naming": "spring-boot"}),
        json!({"sources": ["src/**/*.java"], "exclude": ["**/Other.java"]}),
        json!({"sources": "nope"}),
        json!({"naming": "spring-boot"}),
        json!({}),
    ] {
        let declared = run(root.path(), inputs.clone(), defaults).unwrap();
        let given = options(&json!({"inputs": inputs})).unwrap();
        let by_hand = Pipeline::from(vec![
            files(given.sources.clone(), given.exclude.clone()),
            schema_stage(given.naming.clone()),
            entities_stage(),
        ]);
        assert_eq!(run(root.path(), json!({}), |_| by_hand).unwrap(), declared, "{inputs}");
    }
}

#[test]
fn the_files_stage_s_selection_decides_presence_as_inputs_sources_does() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/Plain.java"), "class Plain {}\n").unwrap();
    let selected = Options {
        sources: Some(list(&["src"])),
        ..Options::default()
    };
    let declared = run(root.path(), json!({"sources": ["src"]}), defaults).unwrap();
    assert_eq!(run(root.path(), json!({}), |_| defaults(&selected)).unwrap(), declared);
    let discovered = run(root.path(), json!({}), defaults).unwrap();
    assert_eq!(discovered["presence"], "absent", "{discovered}");
    let by_hand = run(root.path(), json!({"sources": ["src"]}), |_| defaults(&Options::default())).unwrap();
    assert_eq!(by_hand, discovered);
}
