//! How long each proposal's extractor may run.

use serde_json::{Value, json};

/// Records on each candidate the timeout it runs with (`timeoutMs`): an adopted one's from the definition `authored`
/// holds, which may set its own, and a proposal's from the definition it proposes.
pub(super) fn annotate(candidates: &mut [Value], authored: &[Value]) {
    for candidate in candidates {
        let adopted = authored
            .iter()
            .find(|definition| candidate["adopted"].is_string() && definition["id"] == candidate["adopted"]);
        candidate["timeoutMs"] = json!(crate::runtime::timeout_ms(adopted.unwrap_or(&candidate["definition"])));
    }
}

/// The note `explore` prints for a candidate's timeout: none for the static 30 s, which goes without saying, and the
/// minutes a toolchain gets, worth knowing before a sweep.
pub(super) fn note(candidate: &Value) -> Option<String> {
    let timeout = candidate["timeoutMs"].as_u64().filter(|timeout| *timeout > 30_000)?;
    Some(format!("may run {}", crate::runtime::timeout_text(timeout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adopted_candidate_runs_with_its_own_definitions_timeout() {
        let proposal = json!({"id": "go-public-api", "extractor": "go-public-api", "renderer": "api"});
        let mut candidates = vec![
            json!({"id": "go-public-api", "adopted": "go-public-api", "definition": proposal}),
            json!({"id": "other", "adopted": null, "definition": proposal}),
        ];
        let authored = [json!({"id": "go-public-api", "extractor": "go-public-api", "execution": {"timeoutMs": 120000}})];
        annotate(&mut candidates, &authored);
        assert_eq!(candidates[0]["timeoutMs"], 120000);
        assert_eq!(candidates[1]["timeoutMs"], 240000);
        assert_eq!(note(&candidates[0]).as_deref(), Some("may run 2 min"));
        assert_eq!(note(&json!({"timeoutMs": 30000})), None);
    }
}
