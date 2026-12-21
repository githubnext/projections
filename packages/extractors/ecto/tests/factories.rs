//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_ecto::{Pipeline, entities, extract, files, migrations, options, schemas_stage};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_needs_a_path_as_inputs_paths_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "db", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let by_hand = Pipeline::from(vec![files(Some(vec![])), schemas_stage(), migrations(None), entities()]);
    let failure = extract(&cx, |_| by_hand).unwrap_err();
    let input = options(&json!({"inputs": {"paths": []}})).unwrap_err();
    assert_eq!(format!("{failure:#}"), format!("{input:#}"));
}

/// What `inputs` fails with, or the options it reads.
fn input(inputs: serde_json::Value) -> anyhow::Result<projections_extractor_ecto::Options> {
    options(&json!({"inputs": inputs}))
}

#[test]
fn the_files_and_migrations_stages_check_each_entry_as_their_inputs_do() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "db", "extractor": "ecto-schema", "inputs": {}});
    let blank = || vec![String::new()];
    for (by_hand, inputs) in [
        (
            Pipeline::from(vec![files(Some(blank())), schemas_stage(), migrations(None), entities()]),
            json!({"paths": [""]}),
        ),
        (
            Pipeline::from(vec![files(None), schemas_stage(), migrations(Some(blank())), entities()]),
            json!({"migrations": [""]}),
        ),
    ] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let failure = extract(&cx, |_| by_hand).unwrap_err();
        assert_eq!(
            format!("{failure:#}"),
            format!("{:#}", input(inputs.clone()).unwrap_err()),
            "{inputs}"
        );
    }
}

#[test]
fn a_single_path_or_directory_is_checked_as_a_list_of_one_is() {
    for (single, list) in [
        (json!({"paths": ""}), json!({"paths": [""]})),
        (json!({"paths": " "}), json!({"paths": [" "]})),
        (json!({"migrations": ""}), json!({"migrations": [""]})),
    ] {
        let failure = input(single.clone()).expect_err(&single.to_string());
        assert_eq!(format!("{failure:#}"), format!("{:#}", input(list).unwrap_err()), "{single}");
    }
    let none = input(json!({"migrations": false})).unwrap();
    assert_eq!(none.migrations, Some(vec![]));
    assert_eq!(input(json!({"migrations": []})).unwrap(), none);
}
