//! `forge/v1` and `v2` are a synthetic forge's xorm models (the shape of Gitea's) before and after a change that
//! adds runner groups; `shop` is a GORM shop. Their extractions are read from Go source alone; the forge's are the
//! `database` renderer's Go ORM scenario (`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them).

use projections_extractor_go_orm_schema::collect;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{normalize_extraction, repository_files};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn extract(root: &Path, inputs: Value) -> Value {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": inputs});
    testing::extract(&testing::context(root, definition).with_files(files), collect).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no entity {id}"))
}

fn labels(extraction: &Value, kind: &str) -> Vec<String> {
    let mut found: Vec<String> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == kind)
        .map(|entity| entity["label"].as_str().unwrap().to_owned())
        .collect();
    found.sort();
    found
}

/// The foreign keys: `(table, column, target, inferred)`.
fn foreign_keys(extraction: &Value) -> Vec<(String, String, String, bool)> {
    let mut found: Vec<(String, String, String, bool)> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["data"]["type"] == "foreign-key")
        .map(|entity| {
            let data = &entity["data"];
            (
                data["table"].as_str().unwrap().trim_start_matches("table:").to_owned(),
                data["columns"][0].as_str().unwrap().to_owned(),
                data["target"].as_str().unwrap().trim_start_matches("table:").to_owned(),
                data["inferred"] == true,
            )
        })
        .collect();
    found.sort();
    found
}

#[test]
fn xorm_models_are_tables_named_by_the_mapper_with_inferred_foreign_keys() {
    let head = extract(&fixtures().join("forge/v2"), json!({}));
    assert_eq!(head["presence"], "present");
    assert_eq!(
        labels(&head, "table"),
        [
            "action_runner",
            "action_runner_access",
            "action_runner_group",
            "repository",
            "star",
            "user"
        ]
    );
    // GonicMapper, as db.NewEngine configures it: OwnerID is owner_id, UUID uuid.
    let group = entity(&head, "column:table%3Aaction_runner_group/owner_id");
    assert_eq!(group["data"]["type"], "int64");
    assert_eq!(
        (&group["data"]["nullable"], &group["data"]["default"]),
        (&json!(false), &json!("0"))
    );
    assert_eq!(
        entity(&head, "column:table%3Aaction_runner/uuid")["data"]["databaseType"],
        "CHAR(36)"
    );
    // An embedded db.Base's columns are the table's own, read through its import.
    let created = entity(&head, "column:table%3Auser/created_unix");
    assert_eq!(
        (&created["data"]["field"], &created["data"]["role"]),
        (&json!("CreatedUnix"), &json!("created"))
    );
    // A TableName() method names its table; the mapper names the rest.
    assert_eq!(entity(&head, "table:action_runner_access")["data"]["tableName"], "TableName()");
    // UNIQUE(owner_name) on two fields is one composite unique key.
    let unique = entity(&head, "constraint:table%3Aaction_runner_group/unique/owner_name");
    assert_eq!(unique["data"]["columns"], json!(["owner_id", "lower_name"]));
    // xorm declares no foreign keys: <table>_id columns are linked to the table they name, marked inferred.
    assert_eq!(
        foreign_keys(&head),
        [
            (
                "action_runner".into(),
                "action_runner_group_id".into(),
                "action_runner_group".into(),
                true
            ),
            ("action_runner".into(), "repository_id".into(), "repository".into(), true),
            (
                "action_runner_access".into(),
                "action_runner_group_id".into(),
                "action_runner_group".into(),
                true
            ),
            ("action_runner_access".into(), "repository_id".into(), "repository".into(), true),
            ("star".into(), "repository_id".into(), "repository".into(), true),
            ("star".into(), "user_id".into(), "user".into(), true),
        ]
    );
    let inferred = head["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["kind"] == "foreign-key")
        .unwrap();
    assert_eq!(inferred["confidence"], "derived");
    // owner_id names no table, so it isn't linked; a field tagged "-" isn't a column.
    assert!(!foreign_keys(&head).iter().any(|(_, column, ..)| column == "owner_id"));
    assert!(head["entities"].as_array().unwrap().iter().all(|entity| entity["label"] != "repos"));
    // Only declared keys when inference is off.
    assert!(foreign_keys(&extract(&fixtures().join("forge/v2"), json!({"inferForeignKeys": false}))).is_empty());
}

#[test]
fn the_database_renderer_scenario_is_this_extractor_s_output() {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/database/fixtures");
    for (revision, name) in [("v1", "go-orm-forge-before.json"), ("v2", "go-orm-forge-after.json")] {
        let extraction = normalize_extraction(&extract(&fixtures().join("forge").join(revision), json!({}))).unwrap();
        golden(&renderer.join(name), &extraction);
    }
}

#[test]
fn gorm_models_have_their_associations_foreign_keys() {
    let shop = extract(&fixtures().join("shop"), json!({}));
    assert_eq!(
        labels(&shop, "table"),
        ["customers", "order_lines", "orders", "products", "profiles", "tags"]
    );
    // gorm.Model's fields are the customer's own; its ID is the key.
    let id = entity(&shop, "column:table%3Acustomers/id");
    assert_eq!((&id["data"]["primaryKey"], &id["data"]["type"]), (&json!(true), &json!("uint")));
    assert_eq!(entity(&shop, "column:table%3Acustomers/deleted_at")["data"]["role"], "deleted");
    assert_eq!(entity(&shop, "column:table%3Aorders/coupon")["data"]["field"], "CouponCode");
    assert_eq!(entity(&shop, "column:table%3Aproducts/sku")["data"]["databaseType"], "varchar(64)");
    assert_eq!(entity(&shop, "column:table%3Aprofiles/bio")["data"]["nullable"], true);
    // Unexported and "-" fields aren't columns; association fields aren't either.
    for column in ["internal", "note", "customer", "lines", "tags", "profile", "orders"] {
        assert!(
            !shop["entities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entity| entity["kind"] == "column" && entity["label"] == column),
            "{column}"
        );
    }
    // belongs-to, has-one and has-many declare their keys; OrderLine.ProductID, with no association, is inferred.
    assert_eq!(
        foreign_keys(&shop),
        [
            ("order_lines".into(), "order_id".into(), "orders".into(), false),
            ("order_lines".into(), "product_id".into(), "products".into(), true),
            ("orders".into(), "customer_id".into(), "customers".into(), false),
            ("profiles".into(), "customer_id".into(), "customers".into(), false),
        ]
    );
    let many = shop["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["kind"] == "many-to-many")
        .unwrap();
    assert_eq!(
        (&many["from"], &many["to"], &many["data"]["joinTable"]),
        (&json!("table:products"), &json!("table:tags"), &json!("product_tags"))
    );
    // A composite named index, and a model the call names that no file declares.
    assert_eq!(
        entity(&shop, "constraint:table%3Aorders/index/idx_customer_placed")["data"]["columns"],
        json!(["customer_id", "placed_at"])
    );
    assert_eq!(
        shop["metadata"]["unresolved"][0]["reason"],
        "registers models.Missing, which no Go file read declares as a struct"
    );
}

#[test]
fn a_revision_that_registers_no_models_is_absent() {
    let directory = std::env::temp_dir().join(format!("go-orm-schema-absent-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("main.go"), "package main\n\nfunc main() {}\n").unwrap();
    let extraction = extract(&directory, json!({}));
    std::fs::remove_dir_all(&directory).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["entities"], json!([]));
}
