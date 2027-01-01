//! The rules explore finds apps with, and `projections_django.migrations`' own copy, agree: both label the same apps
//! for each layout, the built-in's fixtures and `apps.py` files written each way the reader here reads. Needs Python 3
//! on `PATH`.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use projections_extractor_django::app_labels;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

/// What the library's `app_labels` says of `files`, whose `apps.py` files are `sources`.
fn library(files: &[String], sources: &BTreeMap<String, String>) -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = std::env::join_paths([manifest.join("../../cli/python"), manifest.join("../sdk-python/django")]).unwrap();
    let script = "import json, sys\nfrom projections_django.migrations import app_labels\nlayout = json.load(sys.stdin)\nprint(json.dumps(app_labels(layout['files'], layout['sources'].get)))\n";
    let mut child = Command::new("python3")
        .args(["-c", script])
        .env_clear()
        .envs(
            ["PATH", "SystemRoot"]
                .into_iter()
                .filter_map(|name| std::env::var_os(name).map(|value| (name, value))),
        )
        .env("PYTHONPATH", path)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("Python 3 is required to check the library agrees");
    serde_json::to_writer(child.stdin.take().unwrap(), &json!({"files": files, "sources": sources})).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let labels: Value = serde_json::from_slice(&output.stdout).unwrap();
    serde_json::from_value(labels).unwrap()
}

/// The files under `root`, sorted, and the text of each `apps.py`.
fn layout(root: &Path) -> (Vec<String>, BTreeMap<String, String>) {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    let sources = files
        .iter()
        .filter(|file| file.ends_with("apps.py"))
        .map(|file| (file.clone(), fs::read_to_string(root.join(file)).unwrap()))
        .collect();
    (files, sources)
}

fn agree(files: &[String], sources: &BTreeMap<String, String>) {
    let rules = app_labels(files, |path| sources.get(path).cloned());
    assert_eq!(rules, library(files, sources), "{files:?}");
}

#[test]
fn the_rules_and_the_library_label_the_same_apps() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../django-migrations/tests/fixtures");
    for fixture in ["bookshop", "kitchen", "labels", "swapper"] {
        let (files, sources) = layout(&fixtures.join(fixture));
        agree(&files, &sources);
    }
    let files: Vec<String> = ["shop/apps.py", "shop/migrations/0001_initial.py", "shop/migrations/__init__.py"]
        .map(str::to_owned)
        .to_vec();
    for apps_py in [
        "from django.apps import AppConfig\n\nclass ShopConfig(AppConfig):\n    name = 'shop'\n",
        "class A(AppConfig):\n    label = 'first'\n\nclass B(AppConfig):\n    label = \"second\"  # the default\n    default = True\n",
        "class A(AppConfig):\n    label = 'first'\nclass B(AppConfig):\n    label = 'second'\n",
        "class A(AppConfig):\n    def ready(self):\n        label = 'inner'\n    label = 'outer'\n",
        "class A(AppConfig):\n\n    # a comment\n    label = 'spaced'\n",
        "class A(AppConfig):\n\tlabel = 'tabbed'\n",
        "LABEL = 'x'\n\nclass A(AppConfig):\n    name = 'shop'\n",
        // Strings as Python writes them: prefixed, parenthesized, escaped and adjacent.
        "class A(AppConfig):\n    label = r'raw'\n",
        "class A(AppConfig):\n    label = u\"unicode\"\n",
        "class A(AppConfig):\n    label = ('wrapped')\n",
        "class A(AppConfig):\n    label = 'it\\'s'\n",
        "class A(AppConfig):\n    label = 'ad' 'jacent'\n",
        "class A(AppConfig):\n    label = ('split'\n             'across')\n",
        "class A(AppConfig):\n    label = f'{x}'\n",
        "class A(AppConfig):\n    label = ('tuple',)\n",
        "class A(AppConfig):\n    label = LABEL\n",
        "class A(AppConfig):\n    label = 'first'\n    label = 'last'\n",
        "class A(AppConfig):\n    label = 'x'\n    default = (True)\nclass B(AppConfig):\n    label = 'y'\n",
        // A class header across lines, and a class in a docstring, which is no class.
        "class A(\n    AppConfig,\n):\n    label = 'multiline'\n",
        "'''\nclass Example(AppConfig):\n    label = 'documented'\n'''\n\nclass A(AppConfig):\n    name = 'shop'\n",
        "class A(AppConfig):\n    \"\"\"An example:\n\nclass B(AppConfig):\n    label = 'inner'\n\"\"\"\n    label = 'real'\n",
        // An `apps.py` the library can't read labels no app.
        "class A(AppConfig):\n    label = 'unterminated\n",
    ] {
        agree(&files, &BTreeMap::from([("shop/apps.py".to_owned(), apps_py.to_owned())]));
    }
}
