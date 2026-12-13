//! An extractor estimates tokens with the version its definition names, never an implicit one.

use projections_extractor_sdk::{Context, estimate_tokens};
use serde_json::json;

fn context(definition: serde_json::Value) -> Context {
    let directory = tempfile::tempdir().unwrap();
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "p", "definition": definition},
        "repository": {"mode": "materialized", "root": directory.path()},
        "capabilities": {"trusted": false, "network": false},
    });
    Context::new("x", request).unwrap()
}

#[test]
fn a_context_estimates_with_its_definitions_estimator() {
    let pinned = context(json!({"tokens": {"estimator": "1", "family": "claude"}}));
    let estimate = pinned.estimate_tokens("Hello there", None).unwrap();
    assert_eq!(estimate, estimate_tokens("Hello there", "1", Some("claude")).unwrap());
    assert_eq!(pinned.estimate_tokens("Hello there", Some("o200k")).unwrap().family, "o200k");
    let error = context(json!({})).estimate_tokens("x", None).unwrap_err().to_string();
    assert!(error.contains(r#""tokens": {"estimator": "1"}"#), "{error}");
}
