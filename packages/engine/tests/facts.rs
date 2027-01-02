//! Facts and fluency (docs/contracts/fluency.md): what each side
//! of a comparison knows, and the one rule that compares a matched pair's
//! facts by it.

use projections_engine::volatility::Declarations;
use projections_engine::{Extraction, normalize, validate_comparison};
use serde_json::{Value, json};

/// An `api/v0` extraction of one declaration with `contract`, and the
/// envelope fields in `envelope`.
fn api(contract: Value, envelope: Value) -> Value {
    let mut extraction = json!({
        "protocolVersion": 0,
        "schema": "api/v0",
        "entities": [{"id": "C", "kind": "class", "label": "C", "data": {"signature": "class C", "contract": contract}}],
        "relationships": [],
    });
    for (key, value) in envelope.as_object().unwrap() {
        extraction[key] = value.clone();
    }
    extraction
}

fn class(extra: Value) -> Value {
    let mut contract = json!({"declaration": "class", "term": "class", "visibility": "public"});
    for (key, value) in extra.as_object().unwrap() {
        contract[key] = value.clone();
    }
    contract
}

const STAMPED: &str = r#"{"fluency": {"api/v0": 3}}"#;

fn stamped() -> Value {
    serde_json::from_str(STAMPED).unwrap()
}

/// How the one declaration of two extractions compares: whether it's
/// unchanged, and the facts only one side knows, as JSON.
fn compared(before: &Value, after: &Value) -> (bool, Value, bool) {
    let (old, new) = (
        Extraction::from_json(before, "").unwrap(),
        Extraction::from_json(after, "").unwrap(),
    );
    let declarations = Declarations::of(&old, &new);
    let assessment = declarations.assess(old.entities()[0].view(), new.entities()[0].view(), None);
    let unrecorded = serde_json::to_value(&assessment.unrecorded).unwrap();
    (assessment.unchanged(), unrecorded, assessment.unrecorded_only(false))
}

fn failure(extraction: &Value) -> (String, String, String) {
    let failure = normalize(extraction, "").expect_err("expected the extraction to be refused");
    (failure[0].code.clone(), failure[0].path.clone(), failure[0].message.clone())
}

#[test]
fn a_default_written_out_is_the_same_as_one_left_out() {
    let before = api(class(json!({"sealed": false, "attributes": []})), json!({}));
    let after = api(class(json!({})), json!({}));
    assert_eq!(compared(&before, &after), (true, json!([]), false));
}

#[test]
fn a_later_fact_one_side_didnt_know_is_no_change_at_its_default() {
    // `typeParameters` came at api/v0 fluency 3: an extraction without fluency knows it only where it writes it.
    let before = api(class(json!({})), json!({}));
    let after = api(class(json!({"typeParameters": []})), stamped());
    assert_eq!(compared(&before, &after), (true, json!([]), false));
}

#[test]
fn a_later_fact_one_side_didnt_know_with_another_value_is_unrecorded() {
    let before = api(class(json!({})), json!({}));
    let parameters = json!([{"name": "T", "constraints": []}]);
    let after = api(class(json!({"typeParameters": parameters})), stamped());
    assert_eq!(
        compared(&before, &after),
        (
            false,
            json!([{"path": ["contract", "typeParameters"], "side": "after", "value": parameters}]),
            true
        )
    );
}

#[test]
fn a_fact_both_sides_know_compares_with_absence_read_as_its_default() {
    let before = api(class(json!({})), stamped());
    let after = api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), stamped());
    let (unchanged, unrecorded, only) = compared(&before, &after);
    assert_eq!((unchanged, unrecorded, only), (false, json!([]), false));
}

#[test]
fn a_fact_listed_as_unrecorded_is_unknown_even_within_fluency() {
    let mut envelope = stamped();
    envelope["unrecorded"] = json!([["contract", "typeParameters"]]);
    let before = api(class(json!({})), envelope);
    let after = api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), stamped());
    let (unchanged, unrecorded, _) = compared(&before, &after);
    assert!(!unchanged);
    assert_eq!(unrecorded[0]["path"], json!(["contract", "typeParameters"]));
}

#[test]
fn an_items_own_unrecorded_makes_a_fact_unknown_for_it() {
    let mut before = api(class(json!({})), stamped());
    before["entities"][0]["unrecorded"] = json!([["contract", "sealed"]]);
    let after = api(class(json!({"sealed": true})), stamped());
    let (_, unrecorded, only) = compared(&before, &after);
    assert_eq!(
        unrecorded,
        json!([{"path": ["contract", "sealed"], "side": "after", "value": true}])
    );
    assert!(only);
}

#[test]
fn a_fact_without_a_default_compares_only_where_both_sides_have_a_value() {
    let before = api(class(json!({})), stamped());
    let after = api(class(json!({"printed": "declare class C {}"})), stamped());
    assert_eq!(compared(&before, &after), (true, json!([]), false));
    let before = api(class(json!({"printed": "declare class C<T> {}"})), stamped());
    assert!(!compared(&before, &after).0);
}

#[test]
fn a_nested_fact_compares_by_position_in_a_list_of_values() {
    // A union constituent's `array` came at fluency 3; the constituents compare without it.
    let union = |array: Option<&str>| {
        let mut constituent = json!({"text": "string[]"});
        if let Some(array) = array {
            constituent["array"] = json!(array);
        }
        json!({"type": {"text": "string[]", "union": [constituent]}})
    };
    let before = api(class(union(None)), json!({}));
    let after = api(class(union(Some("mutable"))), stamped());
    assert_eq!(compared(&before, &after), (true, json!([]), false));
    let before = api(class(union(Some("readonly"))), stamped());
    assert!(!compared(&before, &after).0);
}

#[test]
fn a_newer_fluency_is_refused_with_what_to_do() {
    let (code, path, message) = failure(&api(class(json!({})), json!({"fluency": {"api/v0": 99}})));
    assert_eq!((code.as_str(), path.as_str()), ("newer-fluency", "/fluency/api~1v0"));
    assert_eq!(message, "api/v0 fluency 99; this CLI knows fluency 3: update Projections");
    let graph = json!({"protocolVersion": 0, "schema": "graph/v0", "fluency": {"graph/v0": 1}, "entities": [], "relationships": []});
    assert_eq!(failure(&graph).0, "newer-fluency");
}

#[test]
fn stated_fluency_names_every_followed_schema_with_facts_and_nothing_else() {
    let database = json!({"protocolVersion": 0, "schema": "api/v0", "fluency": {"database/v0": 1}, "entities": [], "relationships": []});
    assert_eq!(failure(&database).0, "invalid-fluency");
    let zero = api(class(json!({})), json!({"fluency": {"api/v0": 0}}));
    assert_eq!(failure(&zero).0, "invalid-fluency");
    let empty = api(class(json!({})), json!({"fluency": {}}));
    assert_eq!(failure(&empty).0, "missing-fluency");
}

#[test]
fn an_extraction_writes_no_fact_above_its_fluency_nor_one_it_lists_as_unrecorded() {
    let above = api(class(json!({"printed": "declare class C {}"})), json!({"fluency": {"api/v0": 2}}));
    let (code, path, _) = failure(&above);
    assert_eq!(
        (code.as_str(), path.as_str()),
        ("fact-beyond-fluency", "/entities/0/data/contract/printed")
    );
    let mut listed = api(class(json!({"sealed": true})), json!({"unrecorded": [["contract", "sealed"]]}));
    assert_eq!(failure(&listed).0, "unrecorded-value");
    listed["unrecorded"] = json!([]);
    listed["entities"][0]["unrecorded"] = json!([["contract", "sealed"]]);
    assert_eq!(failure(&listed).0, "invalid-unrecorded");
    listed.as_object_mut().unwrap().remove("unrecorded");
    assert_eq!(failure(&listed).0, "unrecorded-value");
}

#[test]
fn unrecorded_names_declared_facts_once_each() {
    let unknown = api(class(json!({})), json!({"unrecorded": [["contract", "nonsense"]]}));
    assert_eq!(failure(&unknown).0, "unknown-fact");
    let container = api(class(json!({})), json!({"unrecorded": [["contract", "type", "text"]]}));
    assert_eq!(failure(&container).0, "unknown-fact");
    let twice = api(
        class(json!({})),
        json!({"unrecorded": [["contract", "sealed"], ["contract", "sealed"]]}),
    );
    assert_eq!(failure(&twice).0, "duplicate-unrecorded");
    let nested = api(class(json!({})), json!({"unrecorded": [["contract", "type", "union", "array"]]}));
    assert!(normalize(&nested, "").is_ok());
}

#[test]
fn fluency_and_unrecorded_are_part_of_the_normalized_extraction() {
    let mut extraction = api(
        class(json!({})),
        json!({"fluency": {"api/v0": 3}, "unrecorded": [["contract", "printed"]]}),
    );
    extraction["entities"][0]["unrecorded"] = json!([["contract", "sealed"], ["contract", "abstract"]]);
    let normalized = normalize(&extraction, "").unwrap();
    assert_eq!(normalized["fluency"], json!({"api/v0": 3}));
    assert_eq!(normalized["unrecorded"], json!([["contract", "printed"]]));
    assert_eq!(
        normalized["entities"][0]["unrecorded"],
        json!([["contract", "abstract"], ["contract", "sealed"]])
    );
}

fn change(extra: Value) -> Value {
    let mut change =
        json!({"id": "C", "collection": "entities", "before": ["C"], "after": ["C"], "status": "modified", "correspondence": "exact"});
    for (key, value) in extra.as_object().unwrap() {
        change[key] = value.clone();
    }
    json!({"protocolVersion": 0, "changes": [change], "steps": [{"changes": ["C"]}]})
}

#[test]
fn a_comparison_lists_exactly_the_unrecorded_facts_the_engine_finds() {
    let before = normalize(&api(class(json!({})), json!({})), "").unwrap();
    let after = normalize(
        &api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), stamped()),
        "",
    )
    .unwrap();
    let unrecorded = json!([{"path": ["contract", "typeParameters"], "side": "after", "value": [{"name": "T", "constraints": []}]}]);
    let claimed = change(json!({"unrecorded": unrecorded, "unrecordedOnly": true}));
    assert_eq!(validate_comparison(&before, &after, &claimed).unwrap(), claimed);
    let missing = validate_comparison(&before, &after, &change(json!({}))).unwrap_err();
    assert_eq!(
        (missing[0].code.as_str(), missing[0].path.as_str()),
        ("inconsistent-unrecorded", "/comparison/changes/0/unrecorded")
    );
    let not_only = validate_comparison(&before, &after, &change(json!({"unrecorded": unrecorded}))).unwrap_err();
    assert_eq!(not_only[0].path, "/comparison/changes/0/unrecordedOnly");
}
