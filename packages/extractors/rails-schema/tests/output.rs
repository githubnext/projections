//! rails-schema's output, pinned: the extraction (or failure) and the diagnostics it writes for each case of
//! `tests/fixtures/goldens.json`, byte for byte, so a change to how it is built can prove its output unchanged. The
//! cases and their goldens are a differential corpus: `tests/fixtures/README.md` says where they came from.
//!
//! The goldens are the Rust reader's, which the Ruby program replaced: it runs here with this machine's Ruby 3.3 or
//! newer, as an extraction does. Its SDK writes the entities and relationships in ID order, the order every extraction
//! is read in, so they are compared in that order; everything else is compared byte for byte.

use projections_extractor_rails_schema::collect;
use projections_extractor_sdk::{repository_files, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// `extraction` with its entities and relationships in ID order, by UTF-16 code units, as an extraction is read.
fn ordered(mut extraction: Value) -> Value {
    for field in ["entities", "relationships"] {
        if let Some(items) = extraction[field].as_array_mut() {
            items.sort_by_key(|item| item["id"].as_str().unwrap_or_default().encode_utf16().collect::<Vec<_>>());
        }
    }
    extraction
}

/// Compares the extraction `actual` with the one at `path`, its items in ID order, or writes it there with
/// `PROJECTIONS_UPDATE_GOLDEN=1`.
fn extraction(path: &Path, actual: &Value) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, format!("{}\n", serde_json::to_string_pretty(actual).unwrap())).unwrap();
        return;
    }
    let expected: Value = serde_json::from_str(
        &fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display())),
    )
    .unwrap();
    let expected = format!("{}\n", serde_json::to_string_pretty(&ordered(expected)).unwrap());
    let actual = format!("{}\n", serde_json::to_string_pretty(&ordered(actual.clone())).unwrap());
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// The run's log without the whole error the program's SDK writes at its end when it fails, which the Rust built-in
/// didn't write: the golden log is what the built-in logs.
fn logged(log: &str) -> String {
    let end = if log.starts_with("error: ") {
        Some(0)
    } else {
        log.find("\nerror: ").map(|at| at + 1)
    };
    log[..end.unwrap_or(log.len())].to_owned()
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": inputs});
    let path = std::env::var("PATH").unwrap_or_default();
    let cx = testing::context(root, definition)
        .with_files(files)
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
    match testing::extract(&cx, collect) {
        Ok(value) => extraction(&goldens.join(format!("{name}.json")), &value),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = logged(&cx.diagnostics());
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

#[test]
fn rails_schema_output_is_pinned() {
    let manifest: Value = serde_json::from_str(&fs::read_to_string(fixtures().join("goldens.json")).unwrap()).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    for case in manifest["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        // A copy, so nothing the extraction might write lands in the fixtures.
        let root = scratch.path().join(name);
        copy(&fixtures().join(case["repository"].as_str().unwrap()), &root);
        check(name, &root, case["inputs"].clone());
    }
}
