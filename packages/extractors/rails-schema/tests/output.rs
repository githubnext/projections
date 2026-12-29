//! rails-schema's output, pinned: the extraction (or failure) and the diagnostics it writes for each case of its
//! differential corpus, `tests/fixtures/corpus` (`cases.jsonl`, each case's repository in `repositories.jsonl` or a
//! fixture directory beside it), byte for byte, so a change to how it is built can prove its output unchanged.
//! `tests/fixtures/README.md` says where the corpus came from.
//!
//! The captures are the Rust reader's, which the Ruby program replaced: it runs here with this machine's Ruby 3.3 or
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

/// Each line of the corpus's JSON Lines file `name`, parsed.
fn lines(name: &str) -> Vec<Value> {
    let path = fixtures().join("corpus").join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The bytes `text`, standard base64 with padding, encodes.
fn base64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let (mut bits, mut count) = (0u32, 0u32);
    for byte in text.bytes().filter(|byte| *byte != b'=') {
        let value = ALPHABET.iter().position(|letter| *letter == byte).expect("base64") as u32;
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    bytes
}

/// Writes the packed repository `files` into `root`, byte for byte: each a `path` and its `text`, or its `base64` for
/// bytes that aren't UTF-8.
fn materialize(files: &Value, root: &Path) {
    fs::create_dir_all(root).unwrap();
    for file in files.as_array().unwrap() {
        let path = root.join(file["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes = match file["text"].as_str() {
            Some(text) => text.as_bytes().to_vec(),
            None => base64(file["base64"].as_str().unwrap()),
        };
        fs::write(path, bytes).unwrap();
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

/// What a golden that differs says: the library's golden test writes them.
const ACCEPT: &str = "to accept, set PROJECTIONS_UPDATE_GOLDEN=1 and run the library's golden test (ruby -S rake test in \
                      packages/extractors/sdk-ruby/rails)";

/// Compares the extraction `actual` with the case `name`'s captured one, both with their items in ID order.
fn extraction(name: &str, captured: &Value, actual: &Value) {
    let captured = captured
        .as_str()
        .unwrap_or_else(|| panic!("{name} has no captured extraction; {ACCEPT}"));
    let expected = format!(
        "{}\n",
        serde_json::to_string_pretty(&ordered(serde_json::from_str(captured).unwrap())).unwrap()
    );
    let actual = format!("{}\n", serde_json::to_string_pretty(&ordered(actual.clone())).unwrap());
    assert!(
        expected == actual,
        "{name}'s extraction differs from the output; {ACCEPT}:\n{actual}"
    );
}

/// Compares `actual` with the case `name`'s captured `what`, byte for byte.
fn golden(name: &str, what: &str, captured: Option<&str>, actual: &str) {
    assert!(
        captured.unwrap_or_default() == actual,
        "{name}'s {what} differs from the output; {ACCEPT}:\n{actual}"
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

/// Pins what collecting `root` with the case's `inputs` writes: its captured extraction (or failure), and its
/// diagnostics, empty when it captured none.
fn check(case: &Value, root: &Path) {
    let name = case["name"].as_str().unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "schema", "extractor": "rails-schema", "inputs": case["inputs"]});
    let path = std::env::var("PATH").unwrap_or_default();
    let cx = testing::context(root, definition)
        .with_files(files)
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
    match testing::extract(&cx, collect) {
        Ok(value) => extraction(name, &case["extraction"], &value),
        Err(error) => golden(name, "failure", case["failure"].as_str(), &format!("{error:#}\n")),
    }
    golden(name, "diagnostics", case["diagnostics"].as_str(), &logged(&cx.diagnostics()));
}

#[test]
fn rails_schema_output_is_pinned() {
    let repositories: BTreeMap<String, Value> = lines("repositories.jsonl")
        .into_iter()
        .map(|repository| (repository["name"].as_str().unwrap().to_owned(), repository["files"].clone()))
        .collect();
    let scratch = tempfile::tempdir().unwrap();
    for case in lines("cases.jsonl") {
        // A copy, so nothing the extraction might write lands in the fixtures.
        let root = scratch.path().join(case["name"].as_str().unwrap());
        match case["directory"].as_str() {
            Some(directory) => copy(&fixtures().join(directory), &root),
            None => materialize(&repositories[case["repository"].as_str().unwrap()], &root),
        }
        check(&case, &root);
    }
}

#[test]
fn a_packed_file_of_bytes_that_arent_utf8_is_read_from_its_base64() {
    assert_eq!(base64("aGk="), b"hi");
    assert_eq!(base64("/w=="), [0xff]);
}
