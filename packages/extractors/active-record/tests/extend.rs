//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the examples the README's "Extending" section shows.

use projections_extractor_active_record::{
    Declaration, Dsl, ForeignKey, Options, Pipeline, STAGE_SCHEMAS, Stage, defaults, extract, schemas,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const SCHEMA: &str = r#"ActiveRecord::Schema[7.1].define(version: 2024_09_18_101500) do
  enable_extension "timescaledb"

  create_table "users", force: :cascade do |t|
    t.string "email", null: false
  end

  create_table "readings", id: false, force: :cascade do |t|
    t.bigint "sensor_id", null: false
    t.bigint "created_by_id"
    t.float "value"
    t.datetime "recorded_at", null: false
  end

  create_table "notes", force: :cascade do |t|
    t.text "body"
    t.bigint "created_by_id"
  end

  create_hypertable "readings", time_column: "recorded_at", chunk_time_interval: "1 day"
  add_foreign_key "notes", "users", column: "created_by_id"
end
"#;

/// TimescaleDB's statement: `create_hypertable "table", time_column: "column"` makes the table a hypertable, kept in
/// the table's data.
fn timescale() -> Dsl {
    let mut dsl = Dsl::active_record();
    dsl.define(
        "create_hypertable",
        Declaration::new(|schema, statement| {
            let call = statement.call;
            let name = call.positional().next().and_then(|name| name.name()).map(str::to_owned);
            let column = call.option("time_column").and_then(|column| column.name()).map(str::to_owned);
            match (name.and_then(|name| schema.table_mut(&name)), column) {
                (Some(table), Some(column)) => {
                    table.data.insert("hypertable".into(), json!({"timeColumn": column}));
                }
                _ => schema.skip(statement.expr.line, &statement.expr.text),
            }
            Ok(())
        }),
    );
    dsl
}

/// The team's convention: `created_by_id` refers to the user who created the row, without a database constraint.
fn authors() -> Stage {
    Stage::new("authors", |database| {
        for schema in &mut database.schemas {
            let mut keys = Vec::new();
            for table in schema.tables.iter().filter(|table| !table.view) {
                // A key the schema already declares stays as declared.
                let declared = schema
                    .foreign_keys
                    .iter()
                    .any(|key| key.from == table.name && key.columns == ["created_by_id"]);
                if declared {
                    continue;
                }
                if let Some(column) = table.columns.iter().find(|column| column.name == "created_by_id") {
                    keys.push(ForeignKey {
                        from: table.name.clone(),
                        to: "users".into(),
                        columns: vec![column.name.clone()],
                        references: vec!["id".into()],
                        line: column.line,
                        data: Map::from_iter([("inferred".to_owned(), json!(true))]),
                    });
                }
            }
            schema.foreign_keys.extend(keys);
        }
        Ok(())
    })
}

/// The conventions on top of the built-in: its schemas stage made with TimescaleDB's statement, and a stage after it.
fn compose() -> Pipeline {
    defaults(&Options::default())
        .replace(STAGE_SCHEMAS, schemas(timescale()))
        .after(STAGE_SCHEMAS, [authors()])
}

/// The extraction `pipeline` make of an application whose schema is `SCHEMA`.
fn extraction(pipeline: Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("db")).unwrap();
    fs::write(root.path().join("db/schema.rb"), SCHEMA).unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap()
}

/// The entities by ID.
fn entities(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_schema_conventions_compose_on_the_default() {
    let built_in = extraction(defaults(&Options::default()));
    let extended = extraction(compose());

    // The built-in can't know TimescaleDB's statement: it skips it.
    assert_eq!(built_in["metadata"]["skipped"].as_array().map(Vec::len), Some(1));
    assert_eq!(extended["metadata"]["skipped"], json!([]));
    let (built_in, extended) = (entities(&built_in), entities(&extended));
    let readings = "table:/readings";
    assert_eq!(
        extended[readings]["data"]["hypertable"],
        json!({"timeColumn": "recorded_at"}),
        "{}",
        extended[readings]
    );

    // The convention's foreign key, from the column to the user.
    let key = "constraint:table%3A%2Freadings/foreign-key/%5B%22created_by_id%22%5D/table%3A%2Fusers";
    assert!(!built_in.contains_key(key));
    assert_eq!(extended[key]["data"]["inferred"], true, "{}", extended[key]);
    assert_eq!(extended[key]["evidence"][0]["location"]["line"], 10);

    // Everything else the built-in draws is there, as the built-in draws it (the hypertable but its new data).
    for (id, entity) in &built_in {
        let mut found = extended.get(id).cloned().unwrap_or_else(|| panic!("no {id}"));
        if id == readings {
            found["data"].as_object_mut().unwrap().remove("hypertable");
        }
        assert_eq!(&found, entity, "{id}");
    }
    // A key the schema declares isn't added again.
    assert_eq!(extended.len(), built_in.len() + 1);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| defaults(&Options::default()).after("tables", [authors()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `tables`") && error.contains("rails-schema/files, rails-schema/schemas, rails-schema/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "rails-schema/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("tables", [authors()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `tables`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn a_missing_stage_fails_before_a_snapshot_is_read() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("snapshot.json"), "not json").unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": {"snapshot": "snapshot.json"}});
    let cx = || testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
    // The snapshot isn't JSON, so reading it fails, but the composition's failure comes first.
    let read = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(!read.contains("which it doesn't have"), "{read}");
    let error = format!(
        "{:#}",
        extract(&cx(), |options| defaults(options).after("tables", [authors()])).unwrap_err()
    );
    assert!(error.contains("a stage after `tables`, which it doesn't have"), "{error}");
}
