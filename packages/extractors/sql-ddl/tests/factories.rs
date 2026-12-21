//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_sdk::testing;
use projections_extractor_sql_ddl::{Options, Pipeline, apply_stage, defaults, extract, files, options, types_stage};
use serde_json::{Value, json};
use std::path::Path;

fn failure(by_hand: Pipeline) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": {}});
    let cx = testing::context(root, definition).with_files(vec![]);
    format!("{:#}", extract(&cx, |_| by_hand).unwrap_err())
}

fn input(inputs: Value) -> String {
    format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err())
}

#[test]
fn each_stage_rejects_what_its_inputs_reject() {
    let list = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect::<Vec<_>>();
    let built_in = || defaults(&Options::default());
    let cases = [
        (
            built_in().replace("sql-schema/files", files(Some(list(&[])), None, None)),
            json!({"schema": []}),
        ),
        (
            built_in().replace("sql-schema/files", files(Some(list(&[""])), None, None)),
            json!({"schema": [""]}),
        ),
        (
            built_in().replace("sql-schema/files", files(None, Some(list(&["../x"])), None)),
            json!({"migrations": "../x"}),
        ),
        (
            built_in().replace("sql-schema/apply", apply_stage(list(&["users", ""]))),
            json!({"exclude": ["users", ""]}),
        ),
        (
            built_in().replace("sql-schema/types", types_stage(list(&[" "]))),
            json!({"types": [" "]}),
        ),
    ];
    for (by_hand, inputs) in cases {
        assert_eq!(failure(by_hand), input(inputs.clone()), "{inputs}");
    }
}

#[test]
fn a_single_schema_or_migrations_directory_is_checked_as_a_list_of_one_is() {
    for (single, list) in [
        (json!({"schema": ""}), json!({"schema": [""]})),
        (json!({"migrations": " "}), json!({"migrations": [" "]})),
    ] {
        assert_eq!(input(single.clone()), input(list), "{single}");
    }
}
