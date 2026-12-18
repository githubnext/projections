//! The schema a storefront's SDL files define at two revisions, and their comparison.
//!
//! `storefront/before` and `storefront/after` split one schema across files, beside a file of the storefront's own
//! queries. Between them, a product's category becomes its categories, a search gains a required limit, checkout needs
//! a payment method, a price is deprecated, an order status, a brand and a mutation are added, and a query moves into
//! `extend type Query`. Their extractions are goldens (`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them).

use projections_extractor_graphql_schema::collect;
use projections_extractor_sdk::testing::{self, Process, golden};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn listed(root: &Path, directory: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            listed(root, &path, files);
        } else {
            files.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
}

fn extract(root: &Path, inputs: Value) -> anyhow::Result<Value> {
    let mut files = vec![];
    listed(root, root, &mut files);
    files.sort();
    let definition = json!({"id": "graphql", "extractor": "graphql-schema", "inputs": inputs});
    let extraction = testing::extract(&Process::new(root).context(root, definition).with_files(files), collect)?;
    projections_engine::normalize(&extraction, "").unwrap();
    Ok(extraction)
}

fn status<'a>(comparison: &'a Value, id: &str) -> Option<&'a str> {
    let named = |side: &Value| side.as_array().is_some_and(|ids| ids.iter().any(|named| named == id));
    let changes = comparison["changes"].as_array().unwrap();
    let change = changes
        .iter()
        .find(|change| change["collection"] == "entities" && (named(&change["before"]) || named(&change["after"])));
    change.and_then(|change| change["status"].as_str())
}

#[test]
fn a_storefronts_schema_files_are_one_schema() {
    let before = extract(&fixtures().join("storefront/before"), json!({})).unwrap();
    let after = extract(&fixtures().join("storefront/after"), json!({})).unwrap();
    golden(&fixtures().join("storefront/before.expected.json"), &before);
    golden(&fixtures().join("storefront/after.expected.json"), &after);

    assert_eq!(
        after["metadata"]["files"],
        json!(["schema/catalog.graphql", "schema/orders.graphql", "schema/schema.graphql"])
    );
    let comparison = projections_comparator_default::compare(&before, &after, &json!({})).unwrap();
    for (id, expected) in [
        ("type:Product.category", "removed"),
        ("type:Product.categories", "added"),
        ("type:Product.price", "modified"),
        ("type:Query.search", "modified"),
        ("type:Query.order", "added"),
        ("type:CheckoutInput.paymentMethodId", "added"),
        ("type:SearchResult", "modified"),
        ("type:OrderStatus.CANCELLED", "added"),
        ("type:Order.total", "modified"),
        ("directive:auth", "modified"),
    ] {
        assert_eq!(status(&comparison, id), Some(expected), "{id}");
    }
    for unchanged in ["type:Cart", "type:Category.products", "schema"] {
        assert!(
            status(&comparison, unchanged).is_none_or(|status| status == "unchanged"),
            "{unchanged}"
        );
    }
}

#[test]
fn paths_select_the_files_and_a_revision_without_them_has_no_schema() {
    let root = fixtures().join("storefront/after");
    let ids = |inputs: Value| -> Vec<String> {
        let extraction = extract(&root, inputs).unwrap();
        let entities = extraction["entities"].as_array().unwrap();
        entities.iter().map(|entity| entity["id"].as_str().unwrap().to_owned()).collect()
    };
    let catalog = ids(json!({"paths": ["schema/catalog.graphql"]}));
    assert!(catalog.contains(&"type:Brand".to_owned()) && !catalog.contains(&"type:Order".to_owned()));
    assert!(!ids(json!({"exclude": ["schema/orders.graphql"]})).contains(&"type:Query.order".to_owned()));

    let absent = extract(&root, json!({"paths": ["api/*.graphql"]})).unwrap();
    assert_eq!(absent["entities"], json!([]));
    assert_eq!(absent["presence"], "absent");
    assert!(extract(&root, json!({"paths": []})).is_err());
}

#[test]
fn the_compatibility_rules_fixtures_are_its_extractions() {
    // `rules/before` and `rules/after` make a change of every kind the comparator's GraphQL rules classify; their
    // extractions are its test fixtures.
    let comparator = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../comparators/api-compatibility/fixtures");
    for side in ["before", "after"] {
        let extraction = extract(&fixtures().join("rules").join(side), json!({})).unwrap();
        golden(&comparator.join(format!("graphql-rules-{side}.json")), &extraction);
    }
}
