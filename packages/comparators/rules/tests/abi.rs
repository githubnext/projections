//! The comparator module ABI's functions (`call`, `cover`, `inspect`), natively:
//! the Wasm module exports them over its memory, and tests/module.rs runs it
//! in the sandbox.

use projections_comparator_rules::{Comparator, MAX_INPUT_BYTES, call, cover, inspect};
use serde_json::{Value, json};

const RULES: &str = "format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    count: size(after.entities)\n";

fn extraction(ids: &[&str]) -> Value {
    let entities: Vec<Value> = ids.iter().map(|id| json!({"id": id, "kind": "package", "label": id})).collect();
    json!({"protocolVersion": 0, "schema": "architecture/v0", "entities": entities, "relationships": []})
}

fn input(rules: &str) -> Value {
    json!({"protocolVersion": 0, "before": extraction(&["a"]), "after": extraction(&["a", "b"]), "options": {"rules": rules}})
}

fn run(function: fn(&[u8]) -> Vec<u8>, input: &[u8]) -> Value {
    serde_json::from_slice(&function(input)).unwrap()
}

fn json_call(input: &Value) -> Value {
    run(call, input.to_string().as_bytes())
}

#[test]
fn a_call_returns_the_comparison_the_comparator_makes() {
    let expected = Comparator::from_yaml(RULES)
        .unwrap()
        .compare(&extraction(&["a"]), &extraction(&["a", "b"]), &json!({}))
        .unwrap();
    let output = json_call(&input(RULES));
    assert_eq!(output, expected);
    assert_eq!(output["metadata"]["count"], json!(2));
    let mut with_options = input(RULES);
    with_options["options"]["options"] = json!({});
    assert_eq!(json_call(&with_options), expected);
}

#[test]
fn a_call_rejects_input_it_cannot_read_as_an_error_object() {
    let error = |input: &[u8]| run(call, input)["error"].as_str().unwrap().to_owned();
    assert_eq!(error(&[0xff]), "invalid-unicode at /: Input must be valid UTF-8");
    let mut version = input(RULES);
    version["protocolVersion"] = json!(1);
    assert_eq!(
        error(version.to_string().as_bytes()),
        "unsupported-version at /protocolVersion: Expected protocolVersion 0"
    );
    let mut missing = input(RULES);
    missing["options"] = json!({});
    assert_eq!(
        error(missing.to_string().as_bytes()),
        "invalid-options at /options/rules: Expected the rules file's text"
    );
    let mut unknown = input(RULES);
    unknown["options"]["extra"] = json!(true);
    assert_eq!(
        error(unknown.to_string().as_bytes()),
        "invalid-options at /options/extra: Unknown field"
    );
    // Each of the rules file's problems, one a line.
    let broken = input("format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: nope\n    y: nada\n");
    let lines: Vec<String> = error(broken.to_string().as_bytes()).lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("/metadata/values/x") && lines[1].contains("/metadata/values/y"),
        "{lines:?}"
    );
}

#[test]
fn a_call_takes_input_up_to_its_limit() {
    let mut at = vec![b' '; MAX_INPUT_BYTES];
    let text = input(RULES).to_string();
    at[..text.len()].copy_from_slice(text.as_bytes());
    assert!(run(call, &at).get("error").is_none());
    at.push(b' ');
    assert_eq!(
        run(call, &at)["error"],
        format!(
            "input-size-limit at /: Comparator input exceeds {} MiB",
            MAX_INPUT_BYTES / (1024 * 1024)
        )
    );
}

#[test]
fn cover_returns_the_comparison_and_what_it_covered_even_when_it_fails() {
    let covered = run(cover, input(RULES).to_string().as_bytes());
    assert_eq!(covered["comparison"], json_call(&input(RULES)));
    assert_eq!(covered["coverage"]["format"], "projections.rules-coverage");
    assert!(covered.get("error").is_none());
    // The rules loaded but the comparison failed: what ran is still reported.
    let failing = "format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: after.entities[5].id\n";
    let failed = run(cover, input(failing).to_string().as_bytes());
    assert!(failed["error"].is_string(), "{failed}");
    assert_eq!(failed["coverage"]["format"], "projections.rules-coverage");
    assert!(failed.get("comparison").is_none());
    // An extraction is invalid, so no comparison ran.
    let mut invalid = input(RULES);
    invalid["after"]["entities"] = json!([{"id": "a"}]);
    let rejected = run(cover, invalid.to_string().as_bytes());
    assert!(rejected["error"].as_str().unwrap().contains("/after/entities/0"), "{rejected}");
    assert_eq!(rejected["coverage"], Value::Null);
    // The rules didn't load: there is nothing to report.
    let unloaded = run(cover, input("format: nope").to_string().as_bytes());
    assert!(unloaded["error"].is_string());
    assert_eq!(unloaded["coverage"], Value::Null);
}

#[test]
fn inspect_returns_the_canonical_rules_their_warnings_or_every_problem() {
    let canonical = Comparator::from_yaml(RULES).unwrap().canonical().to_owned();
    assert_eq!(run(inspect, RULES.as_bytes()), json!({"canonical": canonical}));
    let chained =
        "format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: \"1 > 2 ? 'a' : 2 > 3 ? 'b' : 3 > 4 ? 'c' : 'd'\"\n";
    let warned = run(inspect, chained.as_bytes());
    assert_eq!(warned["canonical"], Comparator::from_yaml(chained).unwrap().canonical());
    assert_eq!(warned["warnings"][0]["code"], "chained-conditional");
    assert_eq!(warned["warnings"][0]["path"], "/metadata/values/x");
    assert!(
        warned["warnings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("A chain of 3 conditionals")
    );
    assert_eq!(
        run(inspect, &[0xff]),
        json!({"diagnostics": [{"code": "invalid-unicode", "path": "", "message": "Comparator files are UTF-8"}]})
    );
    let problems = run(
        inspect,
        b"format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: nope\n    y: nada\n",
    );
    let paths: Vec<&str> = problems["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["/metadata/values/x", "/metadata/values/y"]);
    assert!(problems.get("canonical").is_none());
}
