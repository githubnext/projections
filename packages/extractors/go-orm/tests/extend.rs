//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's naming convention composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stage is
//! the example the README's "Extending" section shows.
//!
//! It is also the equivalence test of the built-in's conventions (docs/contracts/conventions.md): the `naming`
//! convention in a definition gives the same extraction as the hand-written stage it stands for, and as the stage the
//! library exports for it.

use projections_extractor_go_orm::{Options, Pipeline, STAGE_MODELS, Stage, conventions, defaults, extract};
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
fn table_prefix() -> Stage {
    Stage::new("table-prefix", |database| {
        for model in database.models.iter_mut().filter(|model| !model.named) {
            model.table = format!("shop_{}", model.table);
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).after(STAGE_MODELS, [table_prefix()])
}

/// The extraction `pipeline` make of the shop.
fn extraction(pipeline: Pipeline) -> Value {
    extraction_of(
        &[("go.mod", GO_MOD), ("cmd/server/main.go", MAIN), ("models/models.go", MODELS)],
        pipeline,
    )
}

/// The extraction `pipeline` make of an application of `files`.
fn extraction_of(files: &[(&str, &str)], pipeline: Pipeline) -> Value {
    extraction_with(files, |_| pipeline, json!({}))
}

/// The extraction `pipeline` make of an application of `files`, for a definition with `inputs`.
fn extraction_with(files: &[(&str, &str)], compose: impl FnOnce(&Options) -> Pipeline, inputs: Value) -> Value {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": inputs});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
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
    let built_in = extraction(defaults(&Options::default()));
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
    let built_in = extraction_of(&files, defaults(&Options::default()));
    let extended = extraction_of(&files, compose());
    assert!(built_in.to_string().contains("\"inferred\":true"), "{built_in}");
    let expected = renamed(&built_in, &[("users", "shop_users"), ("posts", "shop_posts")]);
    assert_eq!(serde_json::to_string(&extended).unwrap(), expected);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| defaults(&Options::default()).after("tables", [table_prefix()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `tables`")
            && error.contains("go-orm-schema/files, go-orm-schema/models, go-orm-schema/conventions, go-orm-schema/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| {
        defaults(&Options::default())
            .before(
                "go-orm-schema/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("tables", [table_prefix()])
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
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

/// The shop's entities and relationships `pipeline` draw for a definition with `inputs`.
fn drawn(compose: impl FnOnce(&Options) -> Pipeline, inputs: Value) -> Value {
    let extraction = extraction_with(
        &[("go.mod", GO_MOD), ("cmd/server/main.go", MAIN), ("models/models.go", MODELS)],
        compose,
        inputs,
    );
    json!({"entities": extraction["entities"], "relationships": extraction["relationships"]})
}

#[test]
fn the_naming_convention_gives_the_extraction_of_the_stage_it_stands_for() {
    let hand_written = drawn(|_| compose(), json!({}));
    let convention = json!({"conventions": {"naming": {"tables": {"prefix": "shop_"}}}});
    assert_eq!(drawn(defaults, convention), hand_written);
    // And of the stage the library exports for it, composed in code.
    let exported = defaults(&Options::default()).after(STAGE_MODELS, [conventions::table_prefix("shop_", "", None)]);
    assert_eq!(drawn(|_| exported, json!({})), hand_written);
}

#[test]
fn a_naming_hook_gives_the_extraction_of_the_stage_it_stands_for() {
    // Hand-written: the tables of types whose name ends in `Order` get a `sales_` prefix; the rest keep the ORM's name.
    let sales = Stage::new("sales", |database| {
        for model in database
            .models
            .iter_mut()
            .filter(|model| !model.named && model.key.1.ends_with("Order"))
        {
            model.table = format!("sales_{}", model.table);
        }
        Ok(())
    });
    let hand_written = drawn(|_| defaults(&Options::default()).after(STAGE_MODELS, [sales]), json!({}));
    let hook = "logical.endsWith('Order') ? 'sales_' + name : null";
    let convention = json!({"conventions": {"naming": {"tables": {"name": hook}}}});
    let by_convention = drawn(defaults, convention);
    assert_eq!(by_convention, hand_written);
    assert!(by_convention.to_string().contains("sales_orders"), "{by_convention}");
    let exported = defaults(&Options::default()).after(STAGE_MODELS, [conventions::table_hook(hook).unwrap()]);
    assert_eq!(drawn(|_| exported, json!({})), hand_written);
}

#[test]
fn without_conventions_the_extraction_is_the_built_ins() {
    let built_in = extraction(defaults(&Options::default()).without(projections_extractor_go_orm::STAGE_CONVENTIONS));
    assert_eq!(extraction(defaults(&Options::default())), built_in);
    assert_eq!(drawn(defaults, json!({"conventions": {"naming": {}}})), drawn(defaults, json!({})));
}

#[test]
fn a_naming_convention_that_isnt_one_fails_to_load_naming_it() {
    let problems = |conventions: Value| -> Vec<String> {
        match conventions::check(&json!({"conventions": conventions})) {
            Ok(()) => vec![],
            Err(problems) => problems.0.iter().map(|p| format!("{}: {}", p.pointer, p.message)).collect(),
        }
    };
    let found = problems(json!({"naming": {"columns": {"case": "snake"}, "tables": {"case": "kebab"}}, "fields": {}}));
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("/inputs/conventions/naming/columns: ") && p.contains("tables only")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|p| p.starts_with("/inputs/conventions/naming/tables/case: ")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("/inputs/conventions/fields: ") && p.contains("its conventions are `naming`")),
        "{found:?}"
    );
    let found = problems(json!({"naming": {"tables": {"name": "logical.size()"}}}));
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("/inputs/conventions/naming/tables/name: ") && p.contains("returns int")),
        "{found:?}"
    );
}

#[test]
fn a_renamed_table_doesnt_take_another_tables_inferred_foreign_keys() {
    // `User` becomes `shop_users`, the name `ShopUser` was given; a post's `shop_user_id` is still `ShopUser`'s.
    let main = "package main\n\nimport (\n\t\"example.com/shop/models\"\n\t\"gorm.io/gorm\"\n)\n\nfunc migrate(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.User{}, &models.ShopUser{}, &models.Post{})\n}\n";
    let models = "package models\n\ntype User struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\ntype ShopUser struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\ntype Post struct {\n\tID         uint `gorm:\"primaryKey\"`\n\tShopUserID uint\n}\n";
    let files = [("go.mod", GO_MOD), ("cmd/server/main.go", main), ("models/models.go", models)];
    let inputs = json!({"conventions": {"naming": {"tables": {"prefix": "shop_"}}}});
    let extraction = extraction_with(&files, defaults, inputs);
    let entities = extraction["entities"].as_array().unwrap();
    let table = |label: &str| {
        entities
            .iter()
            .find(|entity| entity["kind"] == "table" && entity["label"] == label)
            .unwrap()["id"]
            .clone()
    };
    let targets: Vec<&Value> = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == "references")
        .map(|relationship| &relationship["to"])
        .collect();
    assert_eq!(targets, [&table("shop_shop_users")]);
}

#[test]
fn a_renamed_table_doesnt_take_another_tables_plural_name() {
    // A hook renames `User` to `shop_user`, the singular of the name `ShopUser` was given: `shop_user_id` is still
    // `ShopUser`'s, whose given name is its plural.
    let main = "package main\n\nimport (\n\t\"example.com/shop/models\"\n\t\"gorm.io/gorm\"\n)\n\nfunc migrate(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.User{}, &models.ShopUser{}, &models.Post{})\n}\n";
    let models = "package models\n\ntype User struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\ntype ShopUser struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\ntype Post struct {\n\tID         uint `gorm:\"primaryKey\"`\n\tShopUserID uint\n}\n";
    let files = [("go.mod", GO_MOD), ("cmd/server/main.go", main), ("models/models.go", models)];
    let inputs = json!({"conventions": {"naming": {"tables": {"name": "logical == 'User' ? 'shop_user' : null"}}}});
    let extraction = extraction_with(&files, defaults, inputs);
    let entities = extraction["entities"].as_array().unwrap();
    let table = |label: &str| {
        entities
            .iter()
            .find(|entity| entity["kind"] == "table" && entity["label"] == label)
            .unwrap()["id"]
            .clone()
    };
    let targets: Vec<&Value> = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == "references")
        .map(|relationship| &relationship["to"])
        .collect();
    assert_eq!(targets, [&table("shop_users")]);
}

#[test]
fn a_table_named_beyond_ascii_is_found_by_its_name() {
    let main = "package main\n\nimport (\n\t\"example.com/shop/models\"\n\t\"gorm.io/gorm\"\n)\n\nfunc migrate(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.Village{}, &models.Farm{})\n}\n";
    let models = "package models\n\ntype Village struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n\nfunc (Village) TableName() string { return \"köy\" }\n\ntype Farm struct {\n\tID    uint `gorm:\"primaryKey\"`\n\tKoyID uint `gorm:\"column:köy_id\"`\n}\n";
    let files = [("go.mod", GO_MOD), ("cmd/server/main.go", main), ("models/models.go", models)];
    let extraction = extraction_with(&files, defaults, json!({}));
    let targets: Vec<&Value> = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == "references")
        .map(|relationship| &relationship["to"])
        .collect();
    assert_eq!(targets, [&json!("table:k%C3%B6y")]);
}
