//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, and the
//! conventions stage draws the conventions it's given as the definition's are drawn.

use projections_extractor_prisma::conventions::Field;
use projections_extractor_prisma::{
    Options, Pipeline, conventions, defaults, entities, extract, files, options, parse_stage, resolve_stage, schema_files,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

#[test]
fn the_files_stage_and_schema_files_reject_what_inputs_schemas_rejects() {
    let root = tempfile::tempdir().unwrap();
    let list = |schemas: &[&str]| schemas.iter().map(|schema| (*schema).to_owned()).collect::<Vec<_>>();
    for (given, inputs) in [
        (list(&[]), json!({"schemas": []})),
        (list(&[""]), json!({"schema": ""})),
        (list(&[" "]), json!({"schema": " "})),
        (list(&["schema.prisma", "a\0b"]), json!({"schemas": ["schema.prisma", "a\0b"]})),
    ] {
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        let by_hand = Pipeline::from(vec![files(Some(given.clone())), parse_stage(), resolve_stage(), entities()]);
        let failure = run(root.path(), |_| by_hand).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
        let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
        let cx = testing::context(root.path(), definition).with_files(vec![]);
        let helper = schema_files(&cx, &[], Some(&given)).expect_err(&inputs.to_string());
        assert_eq!(format!("{helper:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn the_conventions_stage_draws_the_fields_it_is_given_as_the_definition_s() {
    let root = tempfile::tempdir().unwrap();
    let schema =
        "datasource db {\n  provider = \"sqlite\"\n  url = \"file:dev.db\"\n}\n\n/// @owner payments\nmodel Customer {\n  id Int @id\n}\n";
    fs::write(root.path().join("schema.prisma"), schema).unwrap();
    let inputs = json!({"conventions": {"fields": {"owner": {"on": ["table"], "tag": "owner"}}}});
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": inputs});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let declared = testing::extract(&cx, |cx| extract(cx, defaults)).unwrap();
    let by_hand = defaults(&Options::default()).replace(
        "prisma-schema/conventions",
        conventions(vec![Field::tag("owner", &["table"], "owner")].into()),
    );
    assert_eq!(run(root.path(), |_| by_hand).unwrap(), declared);
    assert_eq!(declared["entities"][0]["data"]["owner"], "payments", "{declared}");
}
