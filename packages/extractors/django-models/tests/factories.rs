//! The helpers work as their inputs do: [`read`] and [`settings_exist`] reject what the definition's inputs reject,
//! before anything runs.

use projections_extractor_django_models::{Options, Read, options, read, settings_exist};
use projections_extractor_sdk::spawn_bounded;
use projections_extractor_sdk::testing;
use serde_json::json;
use std::path::Path;

#[test]
fn read_rejects_what_the_inputs_reject_before_running_anything() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "schema", "extractor": "django-schema", "inputs": {"settings": "settings"}});
    let cx = testing::trusted(root, definition).with_files(vec![]);
    let with = |settings: Option<&str>, root: Option<&str>, python: &str| Options {
        settings: settings.map(str::to_owned),
        root: root.map(str::to_owned),
        python: python.to_owned(),
        ..Options::default()
    };
    for (given, inputs) in [
        (with(Some(""), None, "python3"), json!({"settings": ""})),
        (
            with(Some("settings"), Some("../site"), "python3"),
            json!({"settings": "settings", "root": "../site"}),
        ),
        (
            with(Some("settings"), Some(" "), "python3"),
            json!({"settings": "settings", "root": " "}),
        ),
        (with(Some("settings"), None, ""), json!({"settings": "settings", "python": ""})),
        (
            Options {
                apps: Some(vec![]),
                ..with(Some("settings"), None, "python3")
            },
            json!({"settings": "settings", "apps": []}),
        ),
        (
            Options {
                apps: Some(vec![" ".into()]),
                ..with(Some("settings"), None, "python3")
            },
            json!({"settings": "settings", "apps": [" "]}),
        ),
        (
            Options {
                database: Some("".into()),
                ..with(Some("settings"), None, "python3")
            },
            json!({"settings": "settings", "database": ""}),
        ),
    ] {
        let failure = read(&cx, &given).err().unwrap_or_else(|| panic!("{inputs}"));
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn settings_exist_rejects_a_root_inputs_root_rejects() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "schema", "extractor": "django-schema", "inputs": {}});
    let cx = testing::context(root, definition).with_files(vec![]);
    for directory in ["", "../site"] {
        let failure = settings_exist(&cx, "settings", Some(directory)).expect_err(directory);
        let input = options(&json!({"inputs": {"settings": "settings", "root": directory}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{directory:?}");
    }
}

#[test]
fn read_reads_the_snapshot_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    let schema = |name: &str| json!({"protocolVersion": 0, "schema": "database/v0", "entities": [{"id": name, "kind": "table", "label": name}], "relationships": []});
    std::fs::write(root.path().join("given.json"), schema("table:given").to_string()).unwrap();
    std::fs::write(root.path().join("declared.json"), schema("table:declared").to_string()).unwrap();
    let definition = json!({"id": "schema", "extractor": "django-schema", "inputs": {"snapshot": "declared.json"}});
    let files = vec!["declared.json".to_owned(), "given.json".to_owned()];
    let cx = testing::context(root.path(), definition).with_files(files);
    let given = Options {
        snapshot: Some("given.json".into()),
        ..Options::default()
    };
    let Read::Extraction(extraction) = read(&cx, &given).unwrap() else {
        panic!("a snapshot is an extraction")
    };
    assert_eq!(extraction["metadata"]["snapshot"], "given.json", "{extraction}");
    assert_eq!(extraction["entities"][0]["id"], "table:given", "{extraction}");
}

#[test]
fn the_helper_runs_with_the_options_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("site/shop")).unwrap();
    std::fs::write(root.path().join("site/shop/settings.py"), "").unwrap();
    let inputs = json!({"settings": "declared", "root": "elsewhere", "apps": ["orders"], "database": "replica", "env": {}});
    let definition = json!({"id": "schema", "extractor": "django-schema", "inputs": inputs});
    // The helper echoes the request it's given, which `read` returns as the facts.
    let cx = testing::trusted(root.path(), definition)
        .with_files(vec!["site/shop/settings.py".to_owned()])
        .with_environment(testing::tool_environment())
        .with_tools(|call| spawn_bounded(&["cat".to_owned()], call.cwd, call.stdin, call.environment, call.max_stdout));
    let given = Options {
        settings: Some("shop.settings".into()),
        root: Some("./site/".into()),
        apps: Some(vec!["billing".into()]),
        ..Options::default()
    };
    let Read::Facts(request) = read(&cx, &given).unwrap() else {
        panic!("the helper writes facts")
    };
    let sent = &request["projection"]["definition"]["inputs"];
    assert_eq!(sent["settings"], "shop.settings", "{sent}");
    assert_eq!(sent["root"], "./site/", "{sent}");
    assert_eq!(sent["apps"], json!(["billing"]), "{sent}");
    assert!(sent.get("database").is_none(), "{sent}");
    assert!(sent.get("env").is_none(), "{sent}");
}
