//! The extractor helpers' shared cases (packages/schemas/fixtures/extractor-helpers.json), which the TypeScript,
//! Python and Go SDKs run in full. This SDK builds an extraction with its own values and reports failures in its own
//! words, so it runs the cases that write an extraction and checks what `Context::finish` adds to the one the case
//! returns: its `missingInputs` and `presence`.

use projections_extractor_sdk::Context;
use serde_json::Value;
use std::fs;
use std::path::Path;

const HELPER_CASES: &str = "../../schemas/fixtures/extractor-helpers.json";
/// The fields `Context::finish` writes.
const FINISHED: [&str; 2] = ["missingInputs", "presence"];

/// What `Context::finish` makes of the case's `result`, after its `checks`, on a revision holding its `files`.
fn finish(case: &Value, root: &Path) -> Value {
    let names = case["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    for name in names.iter().filter_map(Value::as_str) {
        let file = root.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    let mut request = case["stdin"].clone();
    request["repository"]["root"] = Value::from(root.to_str().unwrap());
    let cx = Context::new("helper-cases", request).unwrap();
    for check in case["checks"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let argument = check[1].as_str().unwrap();
        match check[0].as_str().unwrap() {
            "subjectExists" => cx.subject_exists(argument).unwrap(),
            "subjectMatches" => cx.subject_matches(argument, cx.files().unwrap()).unwrap(),
            other => panic!("no check {other}"),
        };
    }
    cx.finish(case["result"].clone()).unwrap()
}

#[test]
fn finish_adds_what_the_shared_cases_expect() {
    let text = fs::read_to_string(HELPER_CASES).unwrap();
    let fixture: Value = serde_json::from_str(&text).unwrap();
    let mut ran = 0;
    for case in fixture["cases"].as_array().unwrap() {
        // A case whose helpers fail, or that writes no extraction, is about helpers this SDK spells its own way.
        if case.get("result").is_none() || !case["expected"].is_object() {
            continue;
        }
        let root = tempfile::tempdir().unwrap();
        let finished = finish(case, root.path());
        for field in FINISHED {
            assert_eq!(finished.get(field), case["expected"].get(field), "{}: {field}", case["id"]);
        }
        ran += 1;
    }
    assert!(ran > 0, "no shared case writes an extraction");
}
