//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_python_api::{Options, Pipeline, defaults, extract, modules, options, packages, parse};
use projections_extractor_sdk::{repository_files, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn extraction(root: &Path, pipeline: Pipeline) -> Value {
    let definition = json!({"id": "api", "extractor": "python-public-api", "inputs": {}});
    let path = std::env::var("PATH").unwrap_or_default();
    let cx = testing::context(root, definition)
        .with_files(repository_files(root).unwrap())
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
    testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap()
}

#[test]
fn the_packages_stage_normalizes_its_root_as_inputs_root_is() {
    let root = tempfile::tempdir().unwrap();
    for (path, source) in [
        ("apps/shop/pyproject.toml", "[project]\nname = \"shop\"\n"),
        (
            "apps/shop/shop/__init__.py",
            "def checkout(cart: list) -> int:\n    return len(cart)\n",
        ),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    let options = Options {
        root: "apps/shop".into(),
        ..Options::default()
    };
    let built_in = extraction(root.path(), defaults(&options));
    assert_eq!(built_in["presence"], "present", "{built_in}");
    for written in ["apps/./shop", "./apps/shop/", "apps/shop"] {
        let by_hand = Pipeline::from(vec![packages(written.into(), vec![]), modules(), parse(None)]);
        assert_eq!(extraction(root.path(), by_hand), built_in, "{written}");
    }
}

#[test]
fn the_packages_stage_rejects_what_inputs_root_rejects() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "python-public-api", "inputs": {}});
    for written in ["", " ", "../elsewhere", "apps/\0ledger"] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![packages(written.into(), vec![]), modules(), parse(None)]);
        let failure = extract(&cx, |_| by_hand).expect_err(written);
        let input = options(&json!({"inputs": {"root": written}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{written:?}");
    }
}

#[test]
fn the_packages_and_parse_stages_check_their_parts_as_the_inputs_are() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "python-public-api", "inputs": {}});
    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
    let cases = [
        (
            packages(".".into(), names(&["my-tool"])),
            parse(None),
            json!({"packages": ["my-tool"]}),
        ),
        (
            packages(".".into(), names(&["acme", "", "my-tool"])),
            parse(None),
            json!({"packages": ["acme", "", "my-tool"]}),
        ),
        (
            packages(".".into(), names(&["acme", "my-tool", " "])),
            parse(None),
            json!({"packages": ["acme", "my-tool", " "]}),
        ),
        (packages(".".into(), vec![]), parse(Some(String::new())), json!({"python": ""})),
        (packages(".".into(), vec![]), parse(Some(" ".into())), json!({"python": " "})),
    ];
    for (packages_stage, parse_stage, inputs) in cases {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![packages_stage, modules(), parse_stage]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
