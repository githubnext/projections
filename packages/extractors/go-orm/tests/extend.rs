//! The extension conformance test (docs/design/decomposable-built-ins.md): a team's naming convention composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its pass is
//! the example the README's "Extending" section shows.

use projections_extractor_go_orm::{PASS_MODELS, Pass, Passes, defaults, extract};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;

const GO_MOD: &str = "module example.com/shop\n\ngo 1.22\n";

const MAIN: &str = r#"package main

import (
	"example.com/shop/models"
	"gorm.io/gorm"
)

func migrate(db *gorm.DB) error {
	return db.AutoMigrate(&models.Customer{}, &models.Order{}, &models.AuditEntry{})
}
"#;

const MODELS: &str = r#"package models

// Customer places orders.
type Customer struct {
	ID    uint   `gorm:"primaryKey"`
	Email string `gorm:"uniqueIndex"`
}

// Order is a customer's purchase.
type Order struct {
	ID         uint `gorm:"primaryKey"`
	CustomerID uint `gorm:"index"`
	Customer   Customer
}

// AuditEntry is named by its TableName, which the naming strategy leaves alone.
type AuditEntry struct {
	ID      uint `gorm:"primaryKey"`
	OrderID uint
}

func (AuditEntry) TableName() string { return "audit_log" }
"#;

/// The team's convention: GORM's `NamingStrategy{TablePrefix: "shop_"}`, so every table the ORM names is prefixed.
fn table_prefix() -> Pass {
    Pass::new("table-prefix", |database| {
        for model in database.models.iter_mut().filter(|model| !model.named) {
            model.table = format!("shop_{}", model.table);
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose() -> Passes {
    defaults().after(PASS_MODELS, [table_prefix()])
}

/// The extraction `passes` make of the shop.
fn extraction(passes: Passes) -> Value {
    extraction_of(
        &[("go.mod", GO_MOD), ("cmd/server/main.go", MAIN), ("models/models.go", MODELS)],
        passes,
    )
}

/// The extraction `passes` make of an application of `files`.
fn extraction_of(files: &[(&str, &str)], passes: Passes) -> Value {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, passes)).unwrap()
}

/// The extraction with each of the built-in's table names `rename`d, as text.
fn renamed(extraction: &Value, rename: &[(&str, &str)]) -> String {
    let mut text = serde_json::to_string(extraction).unwrap();
    for (from, to) in rename {
        text = text.replace(from, to);
    }
    text
}

/// The tables the extraction draws, by label.
fn tables(extraction: &Value) -> Vec<String> {
    let mut tables: Vec<String> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "table")
        .map(|entity| entity["label"].as_str().unwrap().to_owned())
        .collect();
    tables.sort();
    tables
}

#[test]
fn a_teams_naming_strategy_composes_on_the_default() {
    let built_in = extraction(defaults());
    let extended = extraction(compose());

    assert_eq!(tables(&built_in), ["audit_log", "customers", "orders"]);
    assert_eq!(tables(&extended), ["audit_log", "shop_customers", "shop_orders"]);

    // Everything else is as the built-in draws it, foreign keys included (the order's declared one, and the audit
    // entry's `order_id` still inferred to the renamed `orders`): the extension only renamed the tables the ORM named.
    let expected = renamed(&built_in, &[("customers", "shop_customers"), ("orders", "shop_orders")]);
    assert_eq!(serde_json::to_string(&extended).unwrap(), expected);
}

#[test]
fn an_inferred_foreign_key_keeps_its_table_when_two_models_share_a_name() {
    let main = "package main\n\nimport (\n\t\"example.com/shop/billing\"\n\t\"example.com/shop/models\"\n\t\"gorm.io/gorm\"\n)\n\nfunc migrate(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.User{}, &billing.User{}, &models.Post{})\n}\n";
    let models = "package models\n\ntype User struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\ntype Post struct {\n\tID     uint `gorm:\"primaryKey\"`\n\tUserID uint\n}\n";
    let billing = "package billing\n\ntype User struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n";
    let files = [
        ("go.mod", GO_MOD),
        ("cmd/server/main.go", main),
        ("models/models.go", models),
        ("billing/billing.go", billing),
    ];
    let built_in = extraction_of(&files, defaults());
    let extended = extraction_of(&files, compose());
    assert!(built_in.to_string().contains("\"inferred\":true"), "{built_in}");
    let expected = renamed(&built_in, &[("users", "shop_users"), ("posts", "shop_posts")]);
    assert_eq!(serde_json::to_string(&extended).unwrap(), expected);
}

#[test]
fn a_composition_naming_a_pass_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, defaults().after("tables", [table_prefix()])).unwrap_err().to_string();
    assert!(
        error.contains("a pass after `tables`") && error.contains("files, models, entities"),
        "{error}"
    );
}

#[test]
fn a_missing_pass_fails_the_composition_before_an_earlier_pass_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(
        &cx,
        defaults()
            .before("files", [Pass::new("fails", |_| anyhow::bail!("an earlier pass failed"))])
            .after("tables", [table_prefix()]),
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
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a pass in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
