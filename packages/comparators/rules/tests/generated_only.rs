//! `generated.only` judges each varied value of the change it is given: only
//! a generated value that varied beyond its tolerance, with no reason, because
//! of named basis parts, makes a change differ only in generated values.

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

fn classes(model: &str, summary: &str) -> Value {
    json!({
        "protocolVersion": 0,
        "schema": "graph/v0",
        "volatile": [{"kinds": ["class"], "path": "/data/summary", "generated": true, "basis": "/data/summaryBasis"}],
        "entities": [{"id": "c", "kind": "class", "label": "c", "data": {
            "summary": summary,
            "summaryBasis": {"input": "sha256:c", "prompt": "sha256:p", "model": model},
        }}],
        "relationships": [],
    })
}

/// `generated.only` of change `c` (which differs only in its generated
/// summary) as given, with `varied` in place of its varied values.
fn only(varied: &[&str]) -> Vec<Value> {
    let mut values = String::new();
    for (index, entry) in varied.iter().enumerate() {
        let change = format!("{{'correspondence': 'exact', 'collection': 'entities', 'id': 'c', 'varied': [{entry}]}}");
        values.push_str(&format!("    v{index}: \"generated.only({change}, ['model'])\"\n"));
    }
    let rules = format!("format: projections.comparator\nversion: 0\nmetadata:\n  values:\n{values}");
    let comparison = Comparator::from_yaml(&rules)
        .and_then(|comparator| comparator.compare(&classes("m@1", "Ships parcels."), &classes("m@2", "Sends parcels."), &json!({})))
        .unwrap_or_else(|failure| panic!("{failure:?}"));
    (0..varied.len())
        .map(|index| comparison["metadata"][format!("v{index}")].clone())
        .collect()
}

#[test]
fn only_a_generated_value_beyond_tolerance_with_no_reason_and_a_basis_counts() {
    assert_eq!(
        only(&[
            "{'generated': true, 'within': false, 'because': ['model']}",
            "{'generated': false, 'within': false, 'because': ['model']}",
            "{'generated': true, 'within': true, 'because': ['model']}",
            "{'generated': true, 'within': false, 'reason': 'Generated only before', 'because': ['model']}",
            "{'generated': true, 'within': false, 'because': []}",
        ]),
        [json!(true), json!(false), json!(false), json!(false), json!(false)]
    );
}
