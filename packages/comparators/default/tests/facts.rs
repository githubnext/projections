//! Facts in the default comparator (docs/contracts/fluency.md): a fact only one side knows, with a value other than
//! its default, makes the pair modified and is listed as `unrecorded`; it's the only difference only for an exact pair.

use projections_comparator_default::compare;
use projections_engine::{normalize, validate_comparison};
use serde_json::{Value, json};

fn api(id: &str, contract: Value, fluency: Option<Value>) -> Value {
    let mut entity = json!({"id": id, "kind": "class", "label": "C", "data": {"signature": "class C",
        "contract": {"declaration": "class", "term": "class", "visibility": "public"}}});
    for (key, value) in contract.as_object().unwrap() {
        entity["data"]["contract"][key] = value.clone();
    }
    if id != "C" {
        entity["previousIds"] = json!(["C"]);
    }
    let mut extraction = json!({"protocolVersion": 0, "schema": "api/v0", "entities": [entity], "relationships": []});
    if let Some(fluency) = fluency {
        extraction["fluency"] = fluency;
    }
    normalize(&extraction, "").unwrap()
}

#[test]
fn a_fact_only_one_side_knows_is_listed_and_is_the_only_difference_of_an_exact_pair() {
    let parameters = json!([{"name": "T", "constraints": []}]);
    let before = api("C", json!({}), None);
    let after = api("C", json!({"typeParameters": parameters}), Some(json!({"api/v0": 3})));
    let comparison = compare(&before, &after, &json!({})).unwrap();
    let change = &comparison["changes"][0];
    assert_eq!(change["status"], "modified");
    assert_eq!(
        change["unrecorded"],
        json!([{"path": ["contract", "typeParameters"], "side": "after", "value": parameters}])
    );
    assert_eq!(change["unrecordedOnly"], true);
    validate_comparison(&before, &after, &comparison).unwrap();
}

#[test]
fn a_renamed_pair_is_never_unrecorded_only() {
    let parameters = json!([{"name": "T", "constraints": []}]);
    let before = api("C", json!({}), None);
    let after = api("D", json!({"typeParameters": parameters}), Some(json!({"api/v0": 3})));
    let comparison = compare(&before, &after, &json!({})).unwrap();
    let change = &comparison["changes"][0];
    assert_eq!(change["correspondence"], "declared");
    assert!(change["unrecorded"].is_array());
    assert!(change.get("unrecordedOnly").is_none());
    validate_comparison(&before, &after, &comparison).unwrap();
}

#[test]
fn a_fact_at_its_default_on_the_side_that_knows_it_is_no_change() {
    let before = api("C", json!({}), None);
    let after = api("C", json!({"typeParameters": []}), Some(json!({"api/v0": 3})));
    let comparison = compare(&before, &after, &json!({})).unwrap();
    assert_eq!(comparison["changes"], json!([]));
}
