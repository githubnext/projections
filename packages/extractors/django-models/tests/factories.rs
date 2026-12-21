//! The helpers work as their inputs do: [`read`] and [`settings_exist`] reject what the definition's inputs reject,
//! before anything runs.

use projections_extractor_django_models::{Options, options, read, settings_exist};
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
