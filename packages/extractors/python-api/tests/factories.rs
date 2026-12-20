//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_python_api::{Options, Pipeline, defaults, extract, modules, packages, parse};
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
