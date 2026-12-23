use super::*;
use projections_extractor_sdk::testing;
use serde_json::json;
use std::fs;

#[test]
fn a_revision_without_the_settings_module_is_absent_and_runs_nothing() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    let definition = json!({"id": "schema", "extractor": EXTRACTOR, "inputs": {"settings": "shop.settings"}});
    // The context's tools are missing, so reaching Python would fail.
    let extraction = testing::extract(&testing::trusted(&root, definition.clone()), |cx| collect(cx, defaults)).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(
        extraction["missingInputs"],
        json!(["**/shop/settings.py", "**/shop/settings/__init__.py"])
    );
    projections_extractor_sdk::normalize_extraction(&extraction).unwrap();
    // A package of settings in a `src/` layout is there: Python runs.
    fs::create_dir_all(root.join("src/shop/settings")).unwrap();
    fs::write(root.join("src/shop/settings/__init__.py"), "").unwrap();
    let cx = testing::trusted(&root, definition);
    assert!(settings_exist(&cx, "shop.settings", None).unwrap());
    assert!(cx.missing_inputs().is_empty());
    // With inputs.root, only the module under it counts.
    let cx = testing::trusted(&root, json!({"id": "schema", "extractor": EXTRACTOR}));
    assert!(settings_exist(&cx, "shop.settings", Some("src")).unwrap());
    assert!(settings_exist(&cx, "shop.settings", Some("./src/.")).unwrap());
    let cx = testing::trusted(&root, json!({"id": "schema", "extractor": EXTRACTOR}));
    assert!(!settings_exist(&cx, "shop.settings", Some("web")).unwrap());
    assert_eq!(cx.missing_inputs(), ["web/shop/settings.py", "web/shop/settings/__init__.py"]);
}

/// The facts of one model with a column, as the helper writes them.
fn facts(models: serde_json::Value) -> Facts {
    Facts::from_value(json!({
        "facts": FACTS_VERSION, "django": "5.2", "python": "3.12", "settings": "shop.settings",
        "backend": "django.db.backends.sqlite3", "apps": null, "models": models, "limitations": [],
    }))
    .unwrap()
}

fn model(label: &str, table: &str) -> serde_json::Value {
    json!({
        "label": label, "app": "shop", "name": "Order", "table": table, "class": "shop.models.Order", "bases": [],
        "attributes": [], "declared": [], "managers": {}, "managed": true, "autoCreated": false, "tablespace": null,
        "comment": null, "primaryKey": null, "uniqueTogether": [], "indexTogether": [], "indexes": [], "constraints": [],
        "relations": [],
        "fields": [{
            "name": "id", "column": "id", "class": "django.db.models.fields.BigAutoField", "bases": [],
            "deconstructed": null, "primaryKey": true, "unique": true, "dbIndex": false, "data": {"type": "BigAutoField"},
        }],
    })
}

#[test]
fn ids_are_the_parts_percent_encoded_as_python_quotes_them() {
    assert_eq!(table_id("shop order/1"), "table:shop%20order%2F1");
    assert_eq!(column_id("orders", "naïve"), "column:table%3Aorders/na%C3%AFve");
    assert_eq!(
        constraint_id("orders", "unique", &["a".into(), "b".into()], None),
        "constraint:table%3Aorders/unique/%5B%22a%22%2C%22b%22%5D"
    );
    assert_eq!(edge_id("contains", "a", "b", ""), "contains:a/b/");
}

#[test]
fn two_models_with_one_table_fail_naming_it() {
    let error = build(
        facts(json!([model("shop.Order", "orders"), model("shop.Copy", "orders")])),
        &defaults(&Options::default()),
    )
    .unwrap_err();
    // Its summary is the built-in's own words; the table is the first error.
    let failed = projections_extractor_sdk::Failed::summarized(&error, projections_extractor_sdk::Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "Two models declare one table, column or key: give each its own name, or keep one's app out with inputs.apps"
    );
    assert_eq!(
        failed.first.map(|first| first.message),
        Some("shop.Copy: Ambiguous database identity table:orders".to_owned())
    );
}

#[test]
fn a_composition_naming_a_missing_stage_fails_listing_its_stages() {
    let pipeline = defaults(&Options::default()).after("views", [Stage::new("noop", |_| Ok(()))]);
    let error = build(facts(json!([model("shop.Order", "orders")])), &pipeline).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the pipeline was to run a stage after `views`, which it doesn't have; its stages are django-schema/tables, django-schema/constraints, django-schema/relations, django-schema/metadata"
    );
}

#[test]
fn a_missing_stage_fails_before_the_snapshot_loads() {
    // The snapshot is the crate's manifest, which isn't JSON: loading it fails, but the composition's failure comes first.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "schema", "extractor": EXTRACTOR, "inputs": {"snapshot": "Cargo.toml"}});
    let cx = || testing::context(root, definition.clone());
    let loaded = format!("{:#}", collect(&cx(), defaults).unwrap_err());
    assert!(!loaded.contains("which it doesn't have"), "{loaded}");
    let error = format!(
        "{:#}",
        collect(&cx(), |options| defaults(options).after("views", [Stage::new("noop", |_| Ok(()))])).unwrap_err()
    );
    assert!(error.contains("a stage after `views`, which it doesn't have"), "{error}");
}

#[test]
fn facts_of_another_version_fail() {
    let error = Facts::from_value(json!({"facts": "django-models/v9"})).unwrap_err();
    assert!(format!("{error:#}").contains("can't read"), "{error:#}");
}
