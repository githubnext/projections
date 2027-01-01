//! The entry's own rules: when it needs trust.

use projections_extractor_rust_public_api::runs_tools;
use serde_json::json;

#[test]
fn importing_rustdoc_json_needs_no_trust() {
    assert!(!runs_tools(&json!({"rustdocJson": "api.json"})));
    assert!(runs_tools(&json!({})));
}
