//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject, and reads
//! what it's given as the definition's inputs are read.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_sql_ddl::{
    Apply, Options, Pipeline, apply_stage, defaults, dialect_stage, extract, files, options, tables, types_stage,
};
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
        // A declared path separates its folders with `/` alone, before its steps are resolved.
        (
            built_in().replace("sql-schema/files", files(Some(list(&["unused\\dir/../schema/*.sql"])), None, None)),
            json!({"schema": ["unused\\dir/../schema/*.sql"]}),
        ),
        (
            built_in().replace("sql-schema/apply", apply_stage(list(&["users", ""]), Apply::default())),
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

#[test]
fn a_pipeline_made_by_hand_reads_what_it_is_given_as_the_inputs_are_read() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sql-schema/tests/fixtures");
    let run = |root: &Path, inputs: Value, compose: &dyn Fn(&Options) -> Pipeline| {
        let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": inputs});
        let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
        testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
    };
    for (fixture, inputs) in [
        ("journal/v2", json!({"migrations": "./reylo/migrations/", "layout": "reylo"})),
        ("journal/v2", json!({"schema": "reylo//schema.sql"})),
        (
            "catalog",
            json!({"migrations": "src/main/resources/db/migration", "layout": "flyway", "dialect": "mariadb", "exclude": ["product_*"]}),
        ),
        ("orders", json!({"types": ["varchr", "public.oops"]})),
        ("inventory", json!({"schema": "db/*.sql", "dialect": "postgresql"})),
        ("billing/v2", json!({"exclude": ["payment*"]})),
    ] {
        let root = fixtures.join(fixture);
        let declared = run(&root, inputs.clone(), &defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        let by_hand = |_: &Options| {
            Pipeline::from(vec![
                files(given.schema.clone(), given.migrations.clone(), given.layout),
                dialect_stage(given.dialect),
                apply_stage(given.exclude.clone(), Apply::default()),
                types_stage(given.types.clone()),
                tables(),
            ])
        };
        assert_eq!(run(&root, json!({}), &by_hand), declared, "{fixture}: {inputs}");
    }
}
