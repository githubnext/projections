//! The crate's answers to `packages/schemas/fixtures/token-estimates.json`, which the conformance test checks and the
//! `conformance` example writes.

use serde_json::{Value, json};
use std::path::PathBuf;

/// Cases this short also pin their pieces.
pub const MAX_PIECES_CHARS: usize = 80;

pub fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../schemas/fixtures/token-estimates.json")
}

/// A case with the crate's answer in place of whatever it held: `expected` (and `pieces`), or `error`.
pub fn answered(case: &Value) -> Value {
    let text = case["text"].as_str().expect("each case has a text");
    let version = case["estimator"].as_str().expect("each case names its estimator");
    let estimate = projections_tokens::estimate(text, version, case["family"].as_str());
    let mut out = json!({"id": case["id"], "text": text, "estimator": version});
    if let Some(family) = case.get("family") {
        out["family"] = family.clone();
    }
    match estimate {
        Ok(estimate) => {
            out["expected"] = json!({
                "estimate": estimate.estimate,
                "low": estimate.low,
                "high": estimate.high,
                "estimator": estimate.estimator,
                "family": estimate.family,
            });
            if text.chars().count() <= MAX_PIECES_CHARS {
                out["pieces"] = pieces(text, version);
            }
        }
        Err(error) => out["error"] = json!(error.to_string()),
    }
    out
}

fn pieces(text: &str, version: &str) -> Value {
    let weights = projections_tokens::estimator(version).expect("a known estimator");
    weights
        .pieces(text)
        .iter()
        .map(|piece| {
            let terms: Vec<Value> = piece
                .terms
                .as_slice()
                .iter()
                .map(|t| json!([t.table.name(&weights.lexicon.scripts), t.length]))
                .collect();
            json!([piece.text, terms])
        })
        .collect()
}

/// The fixture as JSON, written for reading: the cases one key to a line, in the order the description gives.
pub fn render(fixture: &Value) -> String {
    let line = |value: &Value| serde_json::to_string(value).expect("JSON");
    let mut out = String::from("{\n");
    for key in ["version", "description"] {
        out += &format!("  {}: {},\n", line(&json!(key)), line(&fixture[key]));
    }
    out += "  \"cases\": [\n";
    let cases = fixture["cases"].as_array().expect("cases");
    for (index, case) in cases.iter().enumerate() {
        let fields: Vec<String> = ["id", "text", "estimator", "family", "expected", "pieces", "error"]
            .iter()
            .filter(|key| case.get(**key).is_some())
            .map(|key| format!("      {}: {}", line(&json!(key)), line(&case[*key])))
            .collect();
        let comma = if index + 1 < cases.len() { "," } else { "" };
        out += &format!("    {{\n{}\n    }}{comma}\n", fields.join(",\n"));
    }
    out + "  ]\n}\n"
}

/// The fixture as the crate answers it.
pub fn answered_fixture(fixture: &Value) -> Value {
    let mut out = fixture.clone();
    out["cases"] = fixture["cases"].as_array().expect("cases").iter().map(answered).collect();
    out
}
