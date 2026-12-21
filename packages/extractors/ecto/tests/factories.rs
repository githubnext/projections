//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_ecto::{Dsl, Pipeline, entities, extract, files, migrations, options, schemas_stage};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_needs_a_path_as_inputs_paths_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "db", "extractor": "ecto-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let by_hand = Pipeline::from(vec![files(Some(vec![])), schemas_stage(Dsl::ecto()), migrations(None), entities()]);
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
            Pipeline::from(vec![files(Some(blank())), schemas_stage(Dsl::ecto()), migrations(None), entities()]),
            json!({"paths": [""]}),
        ),
        (
            Pipeline::from(vec![files(None), schemas_stage(Dsl::ecto()), migrations(Some(blank())), entities()]),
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

#[test]
fn the_schemas_stage_reads_with_the_dsl_it_was_made_with() {
    use projections_extractor_ecto::{Macro, Options, STAGE_SCHEMAS, defaults};
    use projections_extractor_sdk::repository_files;
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("lib/shop")).unwrap();
    let schema =
        "defmodule Shop.User do\n  use Ecto.Schema\n\n  schema \"users\" do\n    field :email, :string\n    soft_delete()\n  end\nend\n";
    std::fs::write(root.path().join("lib/shop/user.ex"), schema).unwrap();
    let soft_delete = || {
        let mut dsl = Dsl::ecto();
        dsl.define(
            "soft_delete",
            Macro::new(|reader, schema, call, within| {
                if reader
                    .expand(schema, call.statement, "field :deleted_at, :utc_datetime", within)
                    .is_err()
                {
                    schema.unread.push((call.statement.line, call.statement.compact()));
                }
            }),
        );
        dsl
    };
    let columns = |compose: Box<dyn FnOnce(&Options) -> Pipeline>| -> Vec<String> {
        let definition = json!({"id": "db", "extractor": "ecto-schema", "inputs": {}});
        let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
        let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
        let entities = extraction["entities"].as_array().unwrap().iter();
        entities
            .filter(|entity| entity["kind"] == "column")
            .map(|entity| entity["label"].to_string())
            .collect()
    };
    assert!(!columns(Box::new(defaults)).iter().any(|column| column.contains("deleted_at")));
    let by_hand = columns(Box::new(move |_| {
        Pipeline::from(vec![files(None), schemas_stage(soft_delete()), migrations(None), entities()])
    }));
    assert!(by_hand.iter().any(|column| column.contains("deleted_at")), "{by_hand:?}");
    let replaced = columns(Box::new(move |options| {
        defaults(options).replace(STAGE_SCHEMAS, schemas_stage(soft_delete()))
    }));
    assert_eq!(by_hand, replaced);
}
