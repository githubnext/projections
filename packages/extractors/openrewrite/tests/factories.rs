//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, before they read
//! anything, and a pipeline made by hand from the options the definition gives reads the tables as the definition does.

use projections_extractor_openrewrite::{
    Detail, Options, Pipeline, defaults, dependencies_stage, drawing, extract, options, source_root, table_paths, tables, uses_stage,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_stages_and_helpers_reject_what_the_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    let by_hand = |declared: Option<Vec<String>>, packages: Vec<String>, projects: BTreeMap<String, String>, root: Option<&str>| {
        let root = root.map(str::to_owned);
        Pipeline::from(vec![
            tables(declared, root.clone()),
            uses_stage(Detail::Package, packages, root),
            dependencies_stage(projects),
        ])
    };
    let projects = |directory: &str| BTreeMap::from([("core".to_owned(), directory.to_owned())]);
    for (pipeline, inputs) in [
        (by_hand(Some(list(&[])), vec![], BTreeMap::new(), None), json!({"tables": []})),
        (by_hand(Some(list(&[""])), vec![], BTreeMap::new(), None), json!({"tables": ""})),
        (
            by_hand(Some(list(&["rewrite", " "])), vec![], BTreeMap::new(), None),
            json!({"tables": ["rewrite", " "]}),
        ),
        (by_hand(None, vec![], BTreeMap::new(), Some("")), json!({"root": ""})),
        (by_hand(None, vec![], BTreeMap::new(), Some("../..")), json!({"root": "../.."})),
    ] {
        let input = run(empty.path(), inputs.clone(), defaults).unwrap_err();
        assert_eq!(run(empty.path(), json!({}), |_| pipeline).unwrap_err(), input, "{inputs}");
    }
    // The drawing stages, given tables to draw.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openrewrite-data-tables/tests/fixtures/junit5-migration/after");
    for (pipeline, inputs) in [
        (
            by_hand(None, list(&["org.junit", ""]), BTreeMap::new(), None),
            json!({"packages": ["org.junit", ""]}),
        ),
        (by_hand(None, vec![], projects(" "), None), json!({"projects": {"core": " "}})),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(run(&fixture, json!({}), |_| pipeline).unwrap_err(), input, "{inputs}");
    }
    // The helpers.
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {}});
    let cx = testing::context(empty.path(), definition).with_files(vec![]);
    let input = format!("{:#}", options(&json!({"inputs": {"tables": []}})).unwrap_err());
    let drawn = drawing(&cx, None).unwrap();
    assert_eq!(format!("{:#}", table_paths(&cx, Some(&[]), &drawn).unwrap_err()), input);
    let input = run(empty.path(), json!({"root": "../.."}), defaults).unwrap_err();
    assert_eq!(format!("{:#}", source_root(&cx, Some("../..")).unwrap_err()), input);
}

#[test]
fn a_pipeline_made_by_hand_reads_the_tables_as_the_definition_does() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openrewrite-data-tables/tests/fixtures/junit5-migration");
    for inputs in [
        json!({"tables": "./after/rewrite/", "detail": "type", "packages": ["org.junit.*"]}),
        json!({"tables": ["before/rewrite"], "projects": {"Larkspur Core": "larkspur-core"}}),
        json!({"tables": "after/rewrite", "root": "larkspur-core"}),
        json!({"tables": ["missing"]}),
    ] {
        let declared = run(&fixture, inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        let by_hand = Pipeline::from(vec![
            tables(given.tables.clone(), given.root.clone()),
            uses_stage(given.detail, given.packages.clone(), given.root.clone()),
            dependencies_stage(given.projects.clone()),
        ]);
        assert_eq!(run(&fixture, json!({}), |_| by_hand), declared, "{inputs}");
    }
}

#[test]
fn the_options_drawing_reads_the_tables_as_the_stages_do() {
    let empty = tempfile::tempdir().unwrap();
    let cx = testing::context(
        empty.path(),
        json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {}}),
    );
    let given = Options {
        detail: Detail::Type,
        packages: list(&["org.junit.*", "org.mockito."]),
        projects: BTreeMap::from([("Larkspur Core".to_owned(), "larkspur-core".to_owned())]),
        root: Some("./build/".into()),
        ..Options::default()
    };
    let drawn = given.drawing(&cx).unwrap();
    // The prefixes as the uses stage keeps them: `org.junit.*` keeps `org.junit.jupiter`.
    assert_eq!(drawn.packages, ["org.junit", "org.mockito"]);
    assert_eq!(drawn.detail, Detail::Type);
    assert_eq!(drawn.projects, given.projects);
    assert_eq!(drawn.root, source_root(&cx, Some("./build/")).unwrap());
    // `drawing(cx, root)` is the default drawing for a root, without the options' settings.
    let plain = drawing(&cx, Some("./build/")).unwrap();
    assert_eq!(
        (plain.detail, plain.packages.is_empty(), plain.projects.is_empty()),
        (Detail::Package, true, true)
    );
    for (invalid, inputs) in [
        (
            Options {
                packages: list(&["org.junit", ""]),
                ..Options::default()
            },
            json!({"packages": ["org.junit", ""]}),
        ),
        (
            Options {
                root: Some(String::new()),
                ..Options::default()
            },
            json!({"root": ""}),
        ),
        (
            Options {
                projects: BTreeMap::from([("Core".to_owned(), String::new())]),
                ..Options::default()
            },
            json!({"projects": {"Core": ""}}),
        ),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(format!("{:#}", invalid.drawing(&cx).unwrap_err()), input, "{inputs}");
    }
}
