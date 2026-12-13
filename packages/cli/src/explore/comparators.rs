//! The built-in comparator a candidate's definition names, which explore's text says beside it.

use serde_json::Value;

/// The built-in comparator a candidate's definition names, as a note (`compared with api-compatibility`), so the
/// terminal says what its comparisons will classify before it is adopted.
pub(super) fn note(candidate: &Value) -> Option<String> {
    crate::artifact::definition_builtin(&candidate["definition"]).map(|builtin| format!("compared with {}", builtin.id))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    #[test]
    fn a_candidate_says_which_built_in_comparator_its_definition_names() {
        let candidate = |definition: Value| json!({"id": "go-public-api", "title": "Go public API", "definition": definition});
        let named = super::super::text(&[candidate(json!({"extractor": "go-public-api", "comparator": "api-compatibility"}))]);
        assert!(named.contains("(compared with api-compatibility"), "{named}");
        let default = super::super::text(&[candidate(json!({"extractor": "go-dependencies"}))]);
        assert!(!default.contains("compared with"), "{default}");
    }
}
