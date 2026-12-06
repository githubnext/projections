//! The migrations reader against a synthetic three-app project
//! (`fixtures/bookshop`): an app label from `apps.py`, a squashed migration,
//! renamed models and fields, a swappable user model, an automatic
//! many-to-many table, state-only operations, opaque SQL, Python and a custom
//! field class, and a test app left out.

use projections_extractor_django_migrations::{ID, collect};
use projections_extractor_sdk::{normalize_extraction, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn bookshop() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bookshop")
}

fn extract_at(root: &Path, inputs: Value) -> anyhow::Result<Value> {
    let cx = testing::context(root, json!({"id": "database", "extractor": ID, "inputs": inputs}));
    testing::extract(&cx, collect)
}

fn extract(inputs: Value) -> Value {
    let extraction = extract_at(&bookshop(), inputs).unwrap();
    normalize_extraction(&extraction).unwrap();
    extraction
}

fn entities(extraction: &Value) -> BTreeMap<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["id"].as_str().unwrap().to_owned(), e.clone()))
        .collect()
}

fn labels(extraction: &Value, kind: &str) -> Vec<String> {
    let mut labels: Vec<String> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == kind)
        .map(|e| e["label"].as_str().unwrap().to_owned())
        .collect();
    labels.sort();
    labels
}

/// A column's `(type, databaseType, nullable)`.
fn column(entities: &BTreeMap<String, Value>, table: &str, name: &str) -> (String, Value, bool) {
    let id = format!("column:table%3A{table}/{name}");
    let data = &entities.get(&id).unwrap_or_else(|| panic!("no {id}"))["data"];
    (
        data["type"].as_str().unwrap().to_owned(),
        data["databaseType"].clone(),
        data["nullable"] == true,
    )
}

fn relationships(extraction: &Value, kind: &str) -> Vec<(String, String)> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == kind)
        .map(|r| (r["from"].as_str().unwrap().to_owned(), r["to"].as_str().unwrap().to_owned()))
        .collect()
}

#[test]
fn replays_every_app_s_migrations_in_dependency_order() {
    let extraction = extract(json!({"userModel": "accounts.User"}));
    testing::golden(&bookshop().with_extension("expected.json"), &extraction);
    assert_eq!(extraction["presence"], "present");
    assert_eq!(
        labels(&extraction, "table"),
        [
            "accounts_user",
            "catalog_book",
            "catalog_book_tags",
            "catalog_tags",
            "catalog_writer",
            "order_lines",
            "shoporders_order"
        ]
    );
    let entities = entities(&extraction);
    // RenameField renamed the column; AlterField widened the price; RemoveField dropped stock.
    assert_eq!(
        column(&entities, "catalog_book", "name"),
        ("CharField".into(), json!("varchar(200)"), false)
    );
    assert_eq!(
        column(&entities, "catalog_book", "price"),
        ("DecimalField".into(), json!("numeric(10, 2)"), false)
    );
    assert_eq!(
        column(&entities, "catalog_book", "isbn"),
        ("CharField".into(), json!("varchar(13)"), true)
    );
    assert!(!entities.contains_key("column:table%3Acatalog_book/stock"));
    assert!(!entities.contains_key("column:table%3Acatalog_book/title"));
    // RenameModel moved the table, and the key that references it.
    assert_eq!(
        column(&entities, "catalog_book", "author_id"),
        ("ForeignKey".into(), json!("bigint"), false)
    );
    let key = &entities["constraint:table%3Acatalog_book/foreign-key/%5B%22author_id%22%5D"]["data"];
    assert_eq!(key["target"], "table:catalog_writer");
    assert_eq!(key["onDelete"], json!({"callable": "django.db.models.deletion.CASCADE"}));
    assert!(relationships(&extraction, "foreign-key").contains(&(
        "column:table%3Acatalog_book/author_id".into(),
        "column:table%3Acatalog_writer/id".into()
    )));
    // The many-to-many table Django creates, with keys to both tables.
    assert_eq!(
        column(&entities, "catalog_book_tags", "book_id"),
        ("ForeignKey".into(), json!("bigint"), false)
    );
    assert_eq!(
        column(&entities, "catalog_book_tags", "tag_id"),
        ("ForeignKey".into(), json!("bigint"), false)
    );
    assert!(entities.contains_key("constraint:table%3Acatalog_book_tags/unique/%5B%22book_id%22%2C%22tag_id%22%5D"));
    assert!(relationships(&extraction, "references").contains(&(
        "constraint:table%3Acatalog_book_tags/foreign-key/%5B%22tag_id%22%5D".into(),
        "table:catalog_tags".into()
    )));
    // unique_together follows the renamed field; the named index keeps its order; the check is deconstructed.
    assert!(entities.contains_key("constraint:table%3Acatalog_book/unique/%5B%22author_id%22%2C%22name%22%5D"));
    let index = &entities["constraint:table%3Acatalog_book/index/catalog_book_recent"]["data"];
    assert_eq!(
        (&index["columns"], &index["orders"]),
        (&json!(["published", "name"]), &json!(["desc", "asc"]))
    );
    let check = &entities["constraint:table%3Acatalog_book/check/price_not_negative"]["data"];
    assert_eq!(
        check["definition"],
        json!({"class": "django.db.models.CheckConstraint", "args": [], "options": {"condition": {"call": "django.db.models.Q", "args": [["price__gte", 0]]}}})
    );
    // The squashed migration, not those it replaces; its key to the swappable user model.
    assert!(!entities.contains_key("column:table%3Ashoporders_order/legacy_reference"));
    assert_eq!(
        entities["column:table%3Ashoporders_order/placed_at"]["data"]["default"],
        json!({"callable": "django.utils.timezone.now"})
    );
    assert!(entities.contains_key("constraint:table%3Ashoporders_order/index/%5B%22status%22%5D"));
    assert!(relationships(&extraction, "foreign-key").contains(&(
        "column:table%3Ashoporders_order/customer_id".into(),
        "column:table%3Aaccounts_user/id".into()
    )));
    // A state-only table rename applies; the custom field is opaque, never guessed.
    let total = &entities["column:table%3Aorder_lines/total"]["data"];
    assert_eq!(
        (&total["type"], &total["databaseType"], &total["custom"]),
        (&json!("bookshop.fields.MoneyField"), &Value::Null, &json!(true))
    );
    let opaque: Vec<(&str, &str)> = extraction["metadata"]["opaque"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["kind"].as_str().unwrap(), o["source"].as_str().unwrap()))
        .collect();
    assert_eq!(
        opaque,
        [
            ("RunPython", "bookshop/catalog/migrations/0002_book_isbn_alter_book_price.py"),
            ("RunSQL", "bookshop/orders/migrations/0003_orderline.py"),
            ("field", "bookshop/orders/migrations/0003_orderline.py"),
        ]
    );
    let apps: Vec<(&str, &str, &str)> = extraction["metadata"]["apps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["label"].as_str().unwrap(),
                a["path"].as_str().unwrap(),
                a["latest"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        apps,
        [
            ("accounts", "bookshop/accounts", "0001_initial"),
            ("catalog", "bookshop/catalog", "0003_rename_author_writer"),
            ("shoporders", "bookshop/orders", "0003_orderline"),
        ]
    );
}

#[test]
fn the_user_model_defaults_to_django_s_own_which_links_to_no_table() {
    let extraction = extract(json!({}));
    let entities = entities(&extraction);
    let key = &entities["constraint:table%3Ashoporders_order/foreign-key/%5B%22customer_id%22%5D"]["data"];
    assert_eq!(
        (&key["target"], &key["targetModel"]),
        (&json!("table:auth_user"), &json!("auth.user"))
    );
    assert_eq!(column(&entities, "shoporders_order", "customer_id").1, json!("integer"));
    assert_eq!(extraction["metadata"]["externalModels"], json!(["auth.user"]));
    assert!(
        !relationships(&extraction, "references")
            .iter()
            .any(|(_, to)| to == "table:auth_user")
    );
}

#[test]
fn inputs_choose_the_apps_the_backend_and_custom_field_classes() {
    let catalog = extract(json!({"apps": ["bookshop/catalog"]}));
    assert_eq!(
        labels(&catalog, "table"),
        ["catalog_book", "catalog_book_tags", "catalog_tags", "catalog_writer"]
    );
    // Without the default exclusions, the test app is read too.
    let everything = extract(json!({"exclude": []}));
    assert!(labels(&everything, "table").contains(&"testapp_probe".to_owned()));
    let sqlite = extract(json!({"backend": "sqlite", "fields": {"bookshop.fields.MoneyField": "DecimalField"}}));
    let entities = entities(&sqlite);
    assert_eq!(column(&entities, "catalog_book", "price").1, json!("decimal"));
    assert_eq!(
        column(&entities, "order_lines", "total"),
        ("DecimalField".into(), json!("decimal"), false)
    );
    assert!(
        sqlite["metadata"]["opaque"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["kind"] != "field")
    );
    for (inputs, message) in [
        (json!({"backend": "oracle"}), "inputs.backend must be postgresql, mysql or sqlite"),
        (
            json!({"userModel": "User"}),
            "inputs.userModel must name a model as app_label.ModelName",
        ),
        (
            json!({"fields": {"x.Y": "Money"}}),
            "inputs.fields.x.Y must be a Django field class",
        ),
        (json!({"apps": 3}), "inputs.apps must be an array"),
    ] {
        let error = format!("{:#}", extract_at(&bookshop(), inputs.clone()).unwrap_err());
        assert!(error.contains(message), "{inputs}: {error}");
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_revision_without_migrations_is_absent() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    write(&root, "manage.py", "import django\n");
    let extraction = extract_at(&root, json!({})).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["**/migrations/*.py"]));
    assert_eq!(extraction["entities"], json!([]));
    normalize_extraction(&extraction).unwrap();
}

#[test]
fn a_many_to_many_between_equally_named_models_keys_from_and_to() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    write(&root, "inventory/migrations/__init__.py", "");
    write(
        &root,
        "inventory/migrations/0001_initial.py",
        "from django.db import migrations, models\n\nclass Migration(migrations.Migration):\n    initial = True\n    operations = [\n        migrations.CreateModel(name='Product', fields=[('id', models.AutoField(primary_key=True))]),\n    ]\n",
    );
    write(&root, "sales/migrations/__init__.py", "");
    write(
        &root,
        "sales/migrations/0001_initial.py",
        "from django.db import migrations, models\n\nclass Migration(migrations.Migration):\n    initial = True\n    dependencies = [('inventory', '0001_initial')]\n    operations = [\n        migrations.CreateModel(name='Product', fields=[\n            ('id', models.AutoField(primary_key=True)),\n            ('stock', models.ManyToManyField(to='inventory.product')),\n        ]),\n    ]\n",
    );
    let extraction = extract_at(&root, json!({})).unwrap();
    let entities = entities(&extraction);
    column(&entities, "sales_product_stock", "from_product_id");
    column(&entities, "sales_product_stock", "to_product_id");
    normalize_extraction(&extraction).unwrap();
}

#[test]
fn two_apps_with_one_label_and_malformed_migrations_fail_naming_them() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    let initial = "from django.db import migrations\n\nclass Migration(migrations.Migration):\n    operations = []\n";
    for app in ["shop/core", "blog/core"] {
        write(&root, &format!("{app}/migrations/__init__.py"), "");
        write(&root, &format!("{app}/migrations/0001_initial.py"), initial);
    }
    let error = format!("{:#}", extract_at(&root, json!({})).unwrap_err());
    assert!(
        error.contains("The apps in blog/core and shop/core are both labelled core"),
        "{error}"
    );
    write(
        &root,
        "blog/core/migrations/0002_broken.py",
        "class Migration:\n    operations = [migrations.AddField('post', 'x', models.CharField(max_length=3)\n",
    );
    let error = format!("{:#}", extract_at(&root, json!({"apps": "blog/*"})).unwrap_err());
    assert!(error.contains("blog/core/migrations/0002_broken.py:"), "{error}");
}
