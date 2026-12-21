//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are
//! the example the README's "Extending" section shows.
//!
//! The facts are the helper's of an invented company's ledger, `django-schema/tests/fixtures/thistledown`, as
//! `django-schema/tests/output.rs` pins them, so this test needs no Django.

use projections_extractor_django_models::{
    Facts, Options, Pipeline, STAGE_CONSTRAINTS, STAGE_METADATA, STAGE_RELATIONS, STAGE_TABLES, Stage, build, column_id, defaults, table_id,
};
use serde_json::{Value, json};
use std::path::Path;

/// Thistledown's encrypted field: the column holds ciphertext, under a key of its own when it names one (`key_id`).
const ENCRYPTED: &str = "ledger.fields.EncryptedTextField";

/// Thistledown's soft-delete mixin: rows are stamped `deleted_at`, never deleted, and a model can say how long they're
/// kept (`retention_days`).
const SOFT_DELETE: &str = "ledger.models.SoftDeleteModel";

/// Marks each encrypted column, and whether it names a key of its own.
fn encrypted() -> Stage {
    Stage::new("encrypted", |schema| {
        for model in &schema.facts.models {
            for field in model.fields.iter().filter(|field| field.is_a(ENCRYPTED)) {
                if let Some(column) = schema.graph.entity(&column_id(&model.table, &field.column)) {
                    column["data"]["encrypted"] = json!({"ownKey": field.has_option("key_id")});
                }
            }
        }
        Ok(())
    })
}

/// Marks each soft-deleted table with the column that stamps a deleted row, and whether it says how long such rows
/// are kept.
fn soft_delete() -> Stage {
    Stage::new("soft-delete", |schema| {
        for model in schema.facts.models.iter().filter(|model| model.inherits(SOFT_DELETE)) {
            let retention = model.has_attribute("retention_days");
            if let Some(table) = schema.graph.entity(&table_id(&model.table)) {
                table["data"]["softDelete"] = json!({"column": "deleted_at", "retention": retention});
            }
        }
        Ok(())
    })
}

/// Thistledown names each table after its app (`ledger_…`): one a model names otherwise breaks the rule. A table Django
/// names itself (`ledger_invoice`) always keeps it.
fn naming() -> Stage {
    Stage::new("naming", |schema| {
        let mut broken = vec![];
        for model in schema.facts.models.iter().filter(|model| model.declares("db_table")) {
            if !model.table.starts_with(&format!("{}_", model.app)) {
                broken.push(model.table.clone());
                if let Some(table) = schema.graph.entity(&table_id(&model.table)) {
                    table["data"]["namingViolation"] = json!(format!("expected a name starting {}_", model.app));
                }
            }
        }
        if !broken.is_empty() {
            let limitations = schema.metadata.entry("limitations").or_insert_with(|| json!([]));
            if let Some(limitations) = limitations.as_array_mut() {
                limitations.push(json!(format!("Tables named against Thistledown's rule: {}.", broken.join(", "))));
            }
        }
        Ok(())
    })
}

fn facts() -> Facts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/thistledown.facts.json");
    Facts::from_value(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

/// Thistledown's conventions on top of the built-in.
fn thistledown() -> Pipeline {
    defaults(&Options::default())
        .after(STAGE_TABLES, [encrypted(), soft_delete()])
        .after(STAGE_METADATA, [naming()])
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    (extraction["entities"].as_array().unwrap().iter())
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

/// `extraction` without what Thistledown's stages add to it.
fn without_conventions(mut extraction: Value) -> Value {
    for entity in extraction["entities"].as_array_mut().unwrap() {
        if let Some(data) = entity["data"].as_object_mut() {
            for key in ["encrypted", "softDelete", "namingViolation"] {
                data.remove(key);
            }
        }
    }
    let limitations = extraction["metadata"]["limitations"].as_array_mut().unwrap();
    limitations.retain(|limitation| !limitation.as_str().unwrap().contains("Thistledown"));
    extraction
}

#[test]
fn a_team_composes_its_conventions_on_the_built_in() {
    let built_in = build(facts(), &defaults(&Options::default())).unwrap();
    let extended = build(facts(), &thistledown()).unwrap();

    assert_eq!(
        entity(&extended, &column_id("ledger_accounts", "tax_id"))["data"]["encrypted"],
        json!({"ownKey": true})
    );
    assert_eq!(
        entity(&extended, &column_id("ledger_invoice", "memo"))["data"]["encrypted"],
        json!({"ownKey": true})
    );
    assert!(
        entity(&extended, &column_id("ledger_accounts", "name"))["data"]
            .get("encrypted")
            .is_none()
    );
    // The facts name the attribute, inherited or declared again, never its value.
    for table in ["ledger_accounts", "ledger_invoice"] {
        assert_eq!(
            entity(&extended, &table_id(table))["data"]["softDelete"],
            json!({"column": "deleted_at", "retention": true})
        );
    }
    assert!(entity(&extended, &table_id("audit"))["data"].get("softDelete").is_none());
    // `audit` is declared against the rule; `ledger_accounts` is declared by it, and `ledger_invoice` derived.
    assert_eq!(
        entity(&extended, &table_id("audit"))["data"]["namingViolation"],
        "expected a name starting ledger_"
    );
    assert!(
        entity(&extended, &table_id("ledger_accounts"))["data"]
            .get("namingViolation")
            .is_none()
    );
    assert!(
        extended["metadata"]["limitations"]
            .as_array()
            .unwrap()
            .contains(&json!("Tables named against Thistledown's rule: audit."))
    );
    // Every item the built-in draws is there, unchanged, under the same ID.
    assert_eq!(without_conventions(extended), built_in);
}

#[test]
fn a_model_declares_only_the_meta_options_of_its_own_meta() {
    let facts = facts();
    let declares = |label: &str, option: &str| facts.model(label).unwrap().declares(option);
    assert!(declares("ledger.Account", "db_table"));
    // `Invoice` has no Meta of its own: what Django copies from its abstract parent's isn't its declaration.
    assert!(facts.model("ledger.Invoice").unwrap().declared.is_empty());
    assert!(!declares("ledger.Account", "abstract"));
}

#[test]
fn passes_are_replaced_and_left_out_by_name() {
    // Without relations, no foreign key is drawn; everything else is.
    let keyless = build(facts(), &defaults(&Options::default()).without(STAGE_RELATIONS)).unwrap();
    let types: Vec<&Value> = (keyless["entities"].as_array().unwrap().iter())
        .map(|entity| &entity["data"]["type"])
        .collect();
    assert!(!types.contains(&&json!("foreign-key")));
    assert!(types.contains(&&json!("primary-key")));

    // Thistledown's models declare no keys, indexes or constraints of their own, so without that stage it draws the same.
    let replaced = build(
        facts(),
        &defaults(&Options::default()).replace(STAGE_CONSTRAINTS, Stage::new("none", |_| Ok(()))),
    )
    .unwrap();
    assert_eq!(replaced, build(facts(), &defaults(&Options::default())).unwrap());

    let error = build(facts(), &defaults(&Options::default()).before("views", [naming()])).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the pipeline was to run a stage before `views`, which it doesn't have; its stages are django-schema/tables, django-schema/constraints, django-schema/relations, django-schema/metadata"
    );
}
