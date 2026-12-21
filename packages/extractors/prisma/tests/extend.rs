//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stage is
//! the example the README's "Extending" section shows.
//!
//! It is also the equivalence test of the built-in's conventions (docs/contracts/conventions.md): each convention in a
//! definition gives the same extraction as the hand-written stage it stands for, and as the stage the library exports
//! for it.

use projections_extractor_prisma::{
    Options, Pipeline, STAGE_ENTITIES, Stage, column_id, conventions as convention, defaults, extract, table_id,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const SCHEMA: &str = r#"datasource db {
  provider = "postgresql"
  url      = env("DATABASE_URL")
}

/// A customer of the shop.
/// @audited
/// @owner payments
model Customer {
  id      Int     @id @default(autoincrement())
  /// @pii
  email   String  @unique
  /// @pii
  /// @retention 30
  phone   String? @map("phone_number")
  orders  Order[]
}

model Order {
  id         Int      @id @default(autoincrement())
  customer   Customer @relation(fields: [customerId], references: [id])
  customerId Int
}
"#;

/// The team's conventions, written in documentation comments: `/// @pii` marks a field's column as personal data, and
/// `/// @audited` a model's table as audited.
fn conventions() -> Stage {
    Stage::new("house-conventions", |database| {
        let tagged = |docs: &[String], tag: &str| docs.iter().any(|line| line.trim() == tag);
        let mut marks: Vec<(String, &str)> = Vec::new();
        for model in &database.schema.models {
            if tagged(&model.docs, "@audited") {
                marks.push((table_id(model), "audited"));
            }
            for field in model.fields.iter().filter(|field| field.is_column() && tagged(&field.docs, "@pii")) {
                marks.push((column_id(model, &field.name), "pii"));
            }
        }
        for entity in &mut database.entities {
            for (id, key) in &marks {
                if entity["id"] == *id {
                    entity["data"][*key] = json!(true);
                }
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).after(STAGE_ENTITIES, [conventions()])
}

/// The entities `pipeline` draw of an application whose schema is `SCHEMA`, by ID.
fn entities(pipeline: Pipeline) -> Map<String, Value> {
    entities_with(|_| pipeline, json!({}))
}

/// The entities `pipeline` draw of `SCHEMA` for a definition with `inputs`, by ID.
fn entities_with(compose: impl FnOnce(&Options) -> Pipeline, inputs: Value) -> Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("prisma")).unwrap();
    fs::write(root.path().join("prisma/schema.prisma"), SCHEMA).unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": inputs});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_documented_conventions_compose_on_the_default() {
    let built_in = entities(defaults(&Options::default()));
    let extended = entities(compose());

    let marked: Vec<(&str, &str)> = extended
        .iter()
        .flat_map(|(id, entity)| {
            ["audited", "pii"]
                .into_iter()
                .filter(|key| entity["data"].get(*key) == Some(&json!(true)))
                .map(move |key| (id.as_str(), key))
        })
        .collect();
    assert_eq!(
        marked,
        [
            ("column:table%3A%2FCustomer/email", "pii"),
            ("column:table%3A%2FCustomer/phone_number", "pii"),
            ("table:/Customer", "audited"),
        ]
    );

    // Everything else is as the built-in draws it: the same entities, with the conventions' data beside theirs.
    assert_eq!(extended.len(), built_in.len());
    for (id, entity) in &built_in {
        let mut found = extended[id].clone();
        for key in ["audited", "pii"] {
            found["data"].as_object_mut().unwrap().remove(key);
        }
        assert_eq!(&found, entity, "{id}");
    }
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| defaults(&Options::default()).after("tables", [conventions()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `tables`")
            && error.contains("prisma-schema/files, prisma-schema/parse, prisma-schema/resolve, prisma-schema/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| {
        defaults(&Options::default())
            .before(
                "prisma-schema/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("tables", [conventions()])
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
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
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
    let definition = json!({"id": "schema", "extractor": "prisma-schema", "inputs": {"snapshot": "snapshot.json"}});
    let cx = || testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
    // The snapshot isn't JSON, so reading it fails, but the composition's failure comes first.
    let read = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(!read.contains("which it doesn't have"), "{read}");
    let error = format!(
        "{:#}",
        extract(&cx(), |_| defaults(&Options::default()).after("tables", [conventions()])).unwrap_err()
    );
    assert!(error.contains("a stage after `tables`, which it doesn't have"), "{error}");
}

/// A stage that sets `key` on the entities `values` names, by ID: what a hand-written convention does.
fn marks(name: &str, key: &'static str, values: impl Fn(&projections_extractor_prisma::Schema) -> Vec<(String, Value)> + 'static) -> Stage {
    Stage::new(name, move |database| {
        let values = values(&database.schema);
        for entity in &mut database.entities {
            for (id, value) in &values {
                if entity["id"] == *id {
                    entity["data"][key] = value.clone();
                }
            }
        }
        Ok(())
    })
}

/// The tier 1 conventions the README's Extending stage hand-writes, as a definition's data.
fn tag_conventions() -> Value {
    json!({"conventions": {"fields": {
        "pii": {"on": ["column"], "tag": "pii"},
        "audited": {"on": ["table"], "tag": "audited"},
    }}})
}

#[test]
fn a_tag_convention_gives_the_extraction_of_the_stage_it_stands_for() {
    let hand_written = entities(compose());
    assert_eq!(entities_with(defaults, tag_conventions()), hand_written);
    // And of the stages the library exports for them, composed in code.
    let exported = defaults(&Options::default()).after(
        STAGE_ENTITIES,
        [
            convention::tag("pii", &["column"], "pii"),
            convention::tag("audited", &["table"], "audited"),
        ],
    );
    assert_eq!(entities(exported), hand_written);
}

#[test]
fn a_tag_with_text_gives_its_text() {
    let owner = marks("owner", "owner", |schema| {
        let mut values = Vec::new();
        for model in &schema.models {
            if let Some(line) = model.docs.iter().find_map(|line| line.trim().strip_prefix("@owner ")) {
                values.push((table_id(model), json!(line.trim())));
            }
        }
        values
    });
    let hand_written = entities(defaults(&Options::default()).after(STAGE_ENTITIES, [owner]));
    let convention = json!({"conventions": {"fields": {"owner": {"on": ["table", "view"], "tag": "owner"}}}});
    let drawn = entities_with(defaults, convention);
    assert_eq!(drawn, hand_written);
    assert_eq!(drawn["table:/Customer"]["data"]["owner"], json!("payments"));
}

#[test]
fn a_hook_convention_gives_the_extraction_of_the_stage_it_stands_for() {
    // Hand-written: a column's `@retention <days>` tag, as a number of days.
    let retention = marks("retention", "retentionDays", |schema| {
        let mut values = Vec::new();
        for model in &schema.models {
            for field in model.fields.iter().filter(|field| field.is_column()) {
                if let Some(days) = field.docs.iter().find_map(|line| line.trim().strip_prefix("@retention ")) {
                    values.push((column_id(model, &field.name), json!(days.trim().parse::<i64>().unwrap())));
                }
            }
        }
        values
    });
    let hand_written = entities(defaults(&Options::default()).after(STAGE_ENTITIES, [retention]));
    let hook = "has(field.tags.retention) ? int(field.tags.retention) : null";
    let convention = json!({"conventions": {"fields": {"retentionDays": {"on": ["column"], "value": hook}}}});
    let drawn = entities_with(defaults, convention);
    assert_eq!(drawn, hand_written);
    assert_eq!(drawn["column:table%3A%2FCustomer/phone_number"]["data"]["retentionDays"], json!(30));
    let exported = defaults(&Options::default()).after(STAGE_ENTITIES, [convention::hook("retentionDays", &["column"], hook).unwrap()]);
    assert_eq!(entities(exported), hand_written);
}

#[test]
fn a_hook_reads_the_entity_the_built_in_drew() {
    let hook = "entity.data.nullable ? 'optional' : null";
    let drawn = entities_with(
        defaults,
        json!({"conventions": {"fields": {"presence": {"on": ["column"], "value": hook}}}}),
    );
    let optional: Vec<&str> = drawn
        .iter()
        .filter(|(_, entity)| entity["data"].get("presence").is_some())
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(optional, ["column:table%3A%2FCustomer/phone_number"]);
}

#[test]
fn without_conventions_the_extraction_is_the_built_ins() {
    let built_in = entities(defaults(&Options::default()).without(projections_extractor_prisma::STAGE_CONVENTIONS));
    assert_eq!(entities(defaults(&Options::default())), built_in);
    assert_eq!(entities_with(defaults, json!({"conventions": {}})), built_in);
    assert_eq!(entities_with(defaults, json!({"conventions": {"fields": {}}})), built_in);
}

#[test]
fn a_hook_sees_the_entity_as_the_built_in_drew_it_whatever_other_conventions_add() {
    let hook = "size(entity.data)";
    let declared = entities_with(
        defaults,
        json!({"conventions": {"fields": {"first": {"on": ["table"], "value": hook}, "second": {"on": ["table"], "value": hook}}}}),
    );
    let customer = &declared["table:/Customer"]["data"];
    assert_eq!(customer["first"], customer["second"]);
    // Composed as separate stages, too.
    let composed = defaults(&Options::default()).after(
        STAGE_ENTITIES,
        [
            convention::hook("first", &["table"], hook).unwrap(),
            convention::hook("second", &["table"], hook).unwrap(),
        ],
    );
    assert_eq!(entities(composed)["table:/Customer"]["data"], *customer);
    // A tag composed before a hook changes nothing the hook sees, as when both are declared.
    let declared = entities_with(
        defaults,
        json!({"conventions": {"fields": {"owner": {"on": ["table"], "tag": "owner"}, "size": {"on": ["table"], "value": hook}}}}),
    );
    let composed = defaults(&Options::default()).after(
        STAGE_ENTITIES,
        [
            convention::tag("owner", &["table"], "owner"),
            convention::hook("size", &["table"], hook).unwrap(),
        ],
    );
    assert_eq!(entities(composed)["table:/Customer"]["data"], declared["table:/Customer"]["data"]);
}
