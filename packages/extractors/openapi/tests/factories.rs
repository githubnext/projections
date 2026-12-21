//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject, and so do
//! the helpers that take the extensions.

use projections_extractor_openapi::{Options, STAGE_EXTENSIONS, defaults, extensions, extract_source, extract_with, options};
use serde_json::json;

const SOURCE: &str = "openapi: 3.0.3\ninfo:\n  title: Shop\n  version: '1'\npaths: {}\n";

#[test]
fn the_extensions_stage_and_helpers_reject_what_inputs_extensions_rejects() {
    for patterns in [vec!["internal"], vec![""], vec!["x-a", "b", ""], vec![" "]] {
        let given: Vec<String> = patterns.iter().map(|pattern| (*pattern).to_owned()).collect();
        let input = options(&json!({"inputs": {"document": "openapi.yaml", "extensions": patterns}})).unwrap_err();
        let options = Options {
            document: "openapi.yaml".into(),
            extensions: vec![],
        };
        let by_hand = defaults(&options).replace(STAGE_EXTENSIONS, extensions(given.clone()));
        let failure = extract_with("openapi.yaml", SOURCE, by_hand).expect_err(&format!("{patterns:?}"));
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{patterns:?}");
        let helper = extract_source("openapi.yaml", SOURCE, &given).expect_err(&format!("{patterns:?}"));
        assert_eq!(format!("{helper:#}"), format!("{input:#}"), "{patterns:?}");
    }
}
