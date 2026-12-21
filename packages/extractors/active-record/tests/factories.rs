//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_active_record::{Pipeline, entities, extract, files, options, schemas};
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
        let by_hand = Pipeline::from(vec![files(given, inflections.map(str::to_owned)), schemas(), entities()]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
