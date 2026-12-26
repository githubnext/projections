//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_active_record::{Dsl, Pipeline, entities, extract, files, options, schemas};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_rejects_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let list = |schemas: &[&str]| Some(schemas.iter().map(|schema| (*schema).to_owned()).collect::<Vec<_>>());
    for (given, inflections, inputs) in [
        (list(&[]), None, json!({"schemas": []})),
        (list(&[""]), None, json!({"schema": ""})),
        (list(&["db/schema.rb", " "]), None, json!({"schemas": ["db/schema.rb", " "]})),
        (None, Some(""), json!({"inflections": ""})),
        (list(&["nope.rb"]), Some("\0"), json!({"schema": "nope.rb", "inflections": "\0"})),
    ] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![
            files(given, inflections.map(str::to_owned)),
            schemas(Dsl::active_record()),
            entities(),
        ]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn the_schemas_stage_reads_with_the_dsl_it_was_made_with() {
    use projections_extractor_active_record::{Declaration, Options, STAGE_SCHEMAS, defaults};
    use projections_extractor_sdk::repository_files;
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("db")).unwrap();
    let schema = "ActiveRecord::Schema[7.1].define(version: 1) do\n  create_table \"metrics\", force: :cascade do |t|\n    t.datetime \"recorded_at\"\n  end\n\n  create_hypertable \"metrics\", time_column: \"recorded_at\"\nend\n";
    std::fs::write(root.path().join("db/schema.rb"), schema).unwrap();
    let timescale = || {
        let mut dsl = Dsl::active_record();
        dsl.define(
            "create_hypertable",
            Declaration::new(|schema, _| {
                if let Some(table) = schema.table_mut("metrics") {
                    table.data.insert("hypertable".into(), true.into());
                }
                Ok(())
            }),
        );
        dsl
    };
    let hypertable = |compose: Box<dyn FnOnce(&Options) -> Pipeline>| -> serde_json::Value {
        let definition = json!({"id": "db", "extractor": "rails-schema", "inputs": {}});
        let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
        let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
        let entities = extraction["entities"].as_array().unwrap();
        let table = entities.iter().find(|entity| entity["kind"] == "table").unwrap();
        table["data"]["hypertable"].clone()
    };
    assert_eq!(hypertable(Box::new(defaults)), serde_json::Value::Null);
    let by_hand = hypertable(Box::new(move |_| {
        Pipeline::from(vec![files(None, None), schemas(timescale()), entities()])
    }));
    assert_eq!(by_hand, json!(true));
    let replaced = hypertable(Box::new(move |options| {
        defaults(options).replace(STAGE_SCHEMAS, schemas(timescale()))
    }));
    assert_eq!(replaced, json!(true));
}
