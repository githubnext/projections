//! The extension conformance test (docs/design/decomposable-built-ins.md): a team's schema conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its pass is
//! the example the README's "Extending" section shows.

use projections_extractor_prisma::{PASS_ENTITIES, Pass, Passes, column_id, defaults, extract, table_id};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const SCHEMA: &str = r#"datasource db {
  provider = "postgresql"
  url      = env("DATABASE_URL")
}

/// A customer of the shop.
/// @audited
model Customer {
  id      Int     @id @default(autoincrement())
  /// @pii
  email   String  @unique
  /// @pii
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
fn conventions() -> Pass {
    Pass::new("conventions", |database| {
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
fn compose() -> Passes {
    defaults().after(PASS_ENTITIES, [conventions()])
}

/// The entities `passes` draw of an application whose schema is `SCHEMA`, by ID.
fn entities(passes: Passes) -> Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("prisma")).unwrap();
    fs::write(root.path().join("prisma/schema.prisma"), SCHEMA).unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, passes)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_documented_conventions_compose_on_the_default() {
    let built_in = entities(defaults());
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
fn a_composition_naming_a_pass_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, defaults().after("tables", [conventions()])).unwrap_err().to_string();
    assert!(
        error.contains("a pass after `tables`") && error.contains("files, parse, resolve, entities"),
        "{error}"
    );
}

#[test]
fn a_missing_pass_fails_the_composition_before_an_earlier_pass_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(
        &cx,
        defaults()
            .before("files", [Pass::new("fails", |_| anyhow::bail!("an earlier pass failed"))])
            .after("tables", [conventions()]),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("a pass after `tables`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_pass_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults()
            .replace("nope", Pass::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a pass in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn a_missing_pass_fails_before_a_snapshot_is_read() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("snapshot.json"), "not json").unwrap();
    let definition = json!({"id": "schema", "extractor": "prisma-schema", "inputs": {"snapshot": "snapshot.json"}});
    let cx = || testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
    // The snapshot isn't JSON, so reading it fails, but the composition's failure comes first.
    let read = format!("{:#}", extract(&cx(), defaults()).unwrap_err());
    assert!(!read.contains("which it doesn't have"), "{read}");
    let error = format!("{:#}", extract(&cx(), defaults().after("tables", [conventions()])).unwrap_err());
    assert!(error.contains("a pass after `tables`, which it doesn't have"), "{error}");
}
