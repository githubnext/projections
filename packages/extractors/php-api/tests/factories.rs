//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read,
//! and each stage keeps the part of the options it was made with.

use projections_extractor_php_api::{Options, Pipeline, STAGE_MANIFEST, declarations, defaults, extract, manifest, options, parse};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// A package in `packages/shop` with two namespaces.
fn package() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [
        (
            "packages/shop/composer.json",
            r#"{"name": "acme/shop", "autoload": {"psr-4": {"Acme\\Shop\\": "src/"}}}"#,
        ),
        (
            "packages/shop/src/Cart.php",
            "<?php\nnamespace Acme\\Shop;\n\nfinal class Cart {}\n",
        ),
        (
            "packages/shop/src/Admin/Report.php",
            "<?php\nnamespace Acme\\Shop\\Admin;\n\nfinal class Report {}\n",
        ),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

fn extraction(root: &Path, pipeline: Pipeline) -> Value {
    let definition = json!({"id": "api", "extractor": "php-public-api", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap()
}

fn ids(extraction: &Value) -> Vec<&str> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| entity["id"].as_str().unwrap())
        .collect()
}

#[test]
fn the_manifest_stage_normalizes_its_root_as_inputs_root_is() {
    let root = package();
    let options = Options {
        root: "packages/shop".into(),
        namespaces: vec![],
    };
    let built_in = extraction(root.path(), defaults(&options));
    assert!(ids(&built_in).contains(&"php:Acme\\Shop\\Cart"), "{built_in}");
    for written in ["./packages/shop", "packages/./shop/", "packages/shop"] {
        let by_hand = Pipeline::from(vec![manifest(written.into()), parse(), declarations(vec![])]);
        assert_eq!(extraction(root.path(), by_hand), built_in, "{written}");
    }
}

#[test]
fn the_namespaces_belong_to_the_declarations_stage_so_replacing_the_manifest_keeps_them() {
    let root = package();
    let options = Options {
        root: "packages/shop".into(),
        namespaces: vec!["Acme\\Shop\\Admin".into()],
    };
    let built_in = extraction(root.path(), defaults(&options));
    assert!(ids(&built_in).contains(&"php:Acme\\Shop\\Admin\\Report"), "{built_in}");
    assert!(!ids(&built_in).contains(&"php:Acme\\Shop\\Cart"), "{built_in}");
    let replaced = defaults(&options).replace(STAGE_MANIFEST, manifest("./packages/shop".into()));
    assert_eq!(extraction(root.path(), replaced), built_in);
}

#[test]
fn the_manifest_stage_rejects_what_inputs_root_rejects() {
    let root = package();
    let definition = json!({"id": "api", "extractor": "php-public-api", "inputs": {}});
    for written in ["", " ", "../elsewhere", "apps/\0ledger"] {
        let cx = testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
        let by_hand = Pipeline::from(vec![manifest(written.into()), parse(), declarations(vec![])]);
        let failure = extract(&cx, |_| by_hand).expect_err(written);
        let input = options(&json!({"inputs": {"root": written}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{written:?}");
    }
}

#[test]
fn the_declarations_stage_checks_its_namespaces_as_inputs_namespaces_is() {
    let empty = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "php-public-api", "inputs": {}});
    for root in [package(), empty] {
        for namespaces in [vec!["Bad-Name"], vec![""], vec!["Acme\\Shop", "Bad-Name", " "], vec!["\\"]] {
            let cx = testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
            let given = namespaces.iter().map(|namespace| (*namespace).to_owned()).collect();
            let by_hand = Pipeline::from(vec![manifest(".".into()), parse(), declarations(given)]);
            let failure = extract(&cx, |_| by_hand).expect_err(&format!("{namespaces:?}"));
            let input = options(&json!({"inputs": {"namespaces": namespaces}})).unwrap_err();
            assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{namespaces:?}");
        }
    }
}
