//! rails-routes' output, pinned: the extraction (or failure) and the diagnostics it writes for each case of
//! `tests/fixtures/corpus/cases.jsonl`, byte for byte, its repository written out of `corpus/repositories.jsonl`, so a
//! change to how it is built can prove its output unchanged. The cases and their outputs are a differential corpus:
//! `tests/fixtures/README.md` says where they came from.
//!
//! The goldens are the Rust reader's, which the Ruby program replaced: it runs here with this machine's Ruby 3.3 or
//! newer, as an extraction does. Its SDK writes the entities in ID order, the order every extraction is read in, so they
//! are compared in that order; everything else is compared byte for byte. A case with `"dsl"` is an extension's, whose
//! helpers are Ruby: the library's golden test runs it.

use projections_extractor_rails_routes::collect;
use projections_extractor_sdk::{Context, Diagnostic, Failed, Summaries, repository_files, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The bytes `text`, standard Base64 with padding, decodes to.
fn base64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut count = 0;
    let mut bytes = Vec::new();
    for byte in text.bytes().filter(|byte| *byte != b'=') {
        let value = ALPHABET.iter().position(|digit| *digit == byte).expect("a Base64 digit") as u32;
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    bytes
}

/// Each line of the corpus file `name`, as JSON.
fn lines(name: &str) -> Vec<Value> {
    fs::read_to_string(fixtures().join("corpus").join(name))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Writes the corpus repository `files` (each a path and its `text`, or its bytes as `base64`) under `root`.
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

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A context examining `root`, with `inputs`, its files listed, with this process's `PATH`, running tools.
fn context(root: &Path, inputs: Value) -> Context {
    let path = std::env::var("PATH").unwrap_or_default();
    let definition = json!({"id": "routes", "extractor": "rails-routes", "inputs": inputs});
    testing::context(root, definition)
        .with_files(repository_files(root).unwrap())
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout))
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

/// The output `field` the case `case` holds.
fn expected<'a>(case: &'a Value, field: &str) -> &'a str {
    let name = case["name"].as_str().unwrap();
    case[field].as_str().unwrap_or_else(|| panic!("{name} holds no {field}; {ACCEPT}"))
}

/// Compares the extraction `actual` with the one the case holds, both with their items in ID order.
fn extraction(case: &Value, actual: &Value) {
    let expected: Value = serde_json::from_str(expected(case, "extraction")).unwrap();
    let expected = format!("{}\n", serde_json::to_string_pretty(&ordered(expected)).unwrap());
    let actual = format!("{}\n", serde_json::to_string_pretty(&ordered(actual.clone())).unwrap());
    assert!(
        expected == actual,
        "{}'s extraction differs from the output; {ACCEPT}:\n{actual}",
        case["name"].as_str().unwrap_or_default()
    );
}

/// Compares `actual` with the output `field` the case holds, byte for byte.
fn golden(case: &Value, field: &str, actual: &str) {
    assert!(
        expected(case, field) == actual,
        "{}'s {field} differs from the output; {ACCEPT}:\n{actual}",
        case["name"].as_str().unwrap_or_default()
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

/// Pins what collecting `root` with the case's inputs writes: its extraction, or its failure, and its diagnostics.
fn check(case: &Value, root: &Path) {
    let cx = context(root, case["inputs"].clone());
    match testing::extract(&cx, collect) {
        Ok(value) => extraction(case, &value),
        Err(error) => golden(case, "failure", &format!("{error:#}\n")),
    }
    let diagnostics = logged(&cx.diagnostics());
    assert!(
        case["diagnostics"].as_str().unwrap_or_default() == diagnostics,
        "{}'s diagnostics differ from the output; {ACCEPT}:\n{diagnostics}",
        case["name"].as_str().unwrap_or_default()
    );
}

#[test]
fn rails_routes_output_is_pinned() {
    let repositories: BTreeMap<String, Value> = lines("repositories.jsonl")
        .into_iter()
        .map(|repository| (repository["name"].as_str().unwrap().to_owned(), repository["files"].clone()))
        .collect();
    let scratch = tempfile::tempdir().unwrap();
    for case in lines("cases.jsonl") {
        // An extension's case: its helpers are Ruby, which the library's golden test runs.
        if case.get("dsl").is_some() {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        // A repository of its own, so nothing the extraction might write reaches another case.
        let root = scratch.path().join(name);
        materialize(&repositories[case["repository"].as_str().unwrap()], &root);
        check(&case, &root);
    }
}

#[test]
fn a_routes_file_that_doesnt_parse_fails_at_its_line() {
    let directory = tempfile::tempdir().unwrap();
    write(
        directory.path(),
        "config/routes.rb",
        "Rails.application.routes.draw do\n  get \"up\", to: \"health#show\"\n",
    );
    let error = testing::extract(&context(directory.path(), json!({})), collect).unwrap_err();
    // Its summary is the built-in's own words; the syntax error is its first error, at the block that isn't closed.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A routes file doesn't parse as Ruby: fix it, or report it if Ruby runs it"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("this block is never closed").at("config/routes.rb", Some(1)))
    );
}
