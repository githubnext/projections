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
    // A union constituent's `array` came at fluency 3: a side from before it doesn't know it.
    let union = |array: Option<&str>| {
        let mut constituent = json!({"text": "string[]"});
        if let Some(array) = array {
            constituent["array"] = json!(array);
        }
        json!({"type": {"text": "string[]", "union": [constituent]}})
    };
    let before = api(class(union(None)), json!({}));
    let after = api(class(union(Some("mutable"))), stamped());
    let path = json!(["contract", "type", "union", 0, "array"]);
    assert_eq!(
        compared(&before, &after),
        (false, json!([{"path": path, "side": "after", "value": "mutable"}]), true)
    );
    let before = api(class(union(Some("readonly"))), stamped());
    assert_eq!(compared(&before, &after), (false, json!([]), false));
    let before = api(class(union(Some("mutable"))), json!({}));
    assert_eq!(compared(&before, &after), (true, json!([]), false));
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

#[test]
fn a_fact_a_side_knows_at_level_one_compares_as_a_change_not_as_unrecorded() {
    // An extraction without fluency knows a level 1 fact even where it leaves it out.
    let before = api(class(json!({})), json!({}));
    let after = api(class(json!({"sealed": true})), stamped());
    assert_eq!(compared(&before, &after), (false, json!([]), false));
}

#[test]
fn a_contract_on_one_side_of_two_that_know_it_is_no_change() {
    // A contract has no default: an item without one wasn't given one.
    let mut before = api(class(json!({})), stamped());
    before["entities"][0]["data"].as_object_mut().unwrap().remove("contract");
    let after = api(class(json!({"sealed": true})), stamped());
    assert_eq!(compared(&before, &after), (true, json!([]), false));
}

#[test]
fn a_fact_whose_absence_means_there_is_none_compares_as_none() {
    // A constant gaining a value is a change between two extractions that know values...
    let before = api(class(json!({})), stamped());
    let after = api(class(json!({"value": "1"})), stamped());
    assert_eq!(compared(&before, &after), (false, json!([]), false));
    // ...and unrecorded against one from before values, where it's unknown.
    let before = api(class(json!({})), json!({}));
    assert_eq!(
        compared(&before, &after),
        (false, json!([{"path": ["contract", "value"], "side": "after", "value": "1"}]), true)
    );
}

#[test]
fn a_volatile_fact_is_judged_as_volatile_and_never_reported_unrecorded() {
    let volatile = json!({"volatile": [{"path": "/data/contract/typeParameters"}]});
    let before = api(class(json!({})), volatile.clone());
    let mut envelope = stamped();
    envelope["volatile"] = volatile["volatile"].clone();
    let after = api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), envelope);
    let (old, new) = (
        Extraction::from_json(&before, "").unwrap(),
        Extraction::from_json(&after, "").unwrap(),
    );
    let assessment = Declarations::of(&old, &new).assess(old.entities()[0].view(), new.entities()[0].view(), None);
    assert!(assessment.unrecorded.is_empty());
    assert!(assessment.residual.is_empty());
    assert_eq!(assessment.varied.len(), 1);
}

#[test]
fn facts_compare_only_within_one_schema_that_declares_them() {
    let graph = |data: Value| {
        json!({"protocolVersion": 0, "schema": "graph/v0", "relationships": [],
            "entities": [{"id": "C", "kind": "class", "label": "C", "data": {"contract": data}}]})
    };
    // graph/v0 declares no facts, so an explicit default is a change there.
    assert!(!compared(&graph(json!({"sealed": false})), &graph(json!({}))).0);
    // Two schemas never compare their facts either.
    let before = api(class(json!({"sealed": false})), json!({}));
    let after = graph(class(json!({})));
    let (old, new) = (
        Extraction::from_json(&before, "").unwrap(),
        Extraction::from_json(&after, "").unwrap(),
    );
    let assessment = Declarations::of(&old, &new).assess(old.entities()[0].view(), new.entities()[0].view(), None);
    assert!(!assessment.unchanged());
}

#[test]
fn a_relationship_has_no_api_facts() {
    let with = |data: Value| {
        json!({"protocolVersion": 0, "schema": "api/v0",
            "entities": [{"id": "A", "kind": "module", "label": "A"}, {"id": "B", "kind": "module", "label": "B"}],
            "relationships": [{"id": "uses", "kind": "uses", "from": "A", "to": "B", "data": data}]})
    };
    let (old, new) = (
        Extraction::from_json(&with(json!({"contract": {"sealed": false}})), "").unwrap(),
        Extraction::from_json(&with(json!({})), "").unwrap(),
    );
    let assessment = Declarations::of(&old, &new).assess(old.relationships()[0].view(), new.relationships()[0].view(), None);
    assert!(!assessment.unchanged());
}

#[test]
fn nested_facts_compare_by_position_in_lists_of_any_length() {
    let union = |constituents: Value| json!({"type": {"text": "a | b", "union": constituents}});
    let before = api(class(union(json!([{"text": "a"}]))), json!({}));
    let after = api(class(union(json!([{"text": "a", "array": "mutable"}, {"text": "b"}]))), stamped());
    assert!(!compared(&before, &after).0);
}

#[test]
fn a_nested_fact_above_the_stated_fluency_is_refused_where_it_is() {
    let signature = json!({"signatures": [{"parameters": [{"name": "x", "optional": false, "variadic": false, "passing": "value",
        "type": {"text": "string[]", "union": [{"text": "string[]", "array": "mutable"}]}}], "returns": {"text": "void"}}]});
    let (code, path, _) = failure(&api(class(signature), json!({"fluency": {"api/v0": 2}})));
    assert_eq!(
        (code.as_str(), path.as_str()),
        (
            "fact-beyond-fluency",
            "/entities/0/data/contract/signatures/0/parameters/0/type/union/0/array"
        )
    );
}

#[test]
fn a_fluency_level_is_a_positive_integer_in_any_spelling() {
    let extraction = |level: Value| api(class(json!({})), json!({"fluency": {"api/v0": level}}));
    assert_eq!(normalize(&extraction(json!(3.0)), "").unwrap()["fluency"], json!({"api/v0": 3}));
    for level in [json!(2.5), json!(-1), json!("3"), json!(5_000_000_000u64)] {
        assert_eq!(failure(&extraction(level)).0, "invalid-fluency");
    }
}

#[test]
fn the_extraction_reports_the_fluency_and_facts_it_states() {
    let mut envelope = stamped();
    envelope["unrecorded"] = json!([["contract", "printed"]]);
    let extraction = Extraction::from_json(&api(class(json!({})), envelope), "").unwrap();
    assert_eq!(extraction.fluency(), Some(&[("api/v0", 3)][..]));
    assert_eq!(extraction.unrecorded(), &[vec!["contract".to_owned(), "printed".to_owned()]]);
    let unstated = Extraction::from_json(&api(class(json!({})), json!({})), "").unwrap();
    assert_eq!(unstated.fluency(), None);
    assert!(unstated.unrecorded().is_empty());
}

#[test]
fn unrecorded_lists_and_paths_are_bounded() {
    let listed = |paths: Value| api(class(json!({})), json!({"unrecorded": paths}));
    let many: Vec<Value> = (0..256).map(|index| json!(["contract", format!("f{index}")])).collect();
    assert_eq!(failure(&listed(json!(many))).0, "unknown-fact");
    let mut over = many.clone();
    over.push(json!(["contract", "sealed"]));
    assert_eq!(failure(&listed(json!(over))).0, "invalid-unrecorded");
    assert_eq!(failure(&listed(json!([[]]))).0, "invalid-fact-path");
    let deep: Vec<String> = (0..32).map(|index| format!("k{index}")).collect();
    assert_eq!(failure(&listed(json!([deep]))).0, "unknown-fact");
    let deeper: Vec<String> = (0..33).map(|index| format!("k{index}")).collect();
    assert_eq!(failure(&listed(json!([deeper]))).0, "invalid-fact-path");
    assert_eq!(failure(&listed(json!([["contract", ""]]))).0, "invalid-type");
}

#[test]
fn a_change_lists_unrecorded_facts_in_the_form_the_engine_reads() {
    let before = normalize(&api(class(json!({})), json!({})), "").unwrap();
    let parameters = json!([{"name": "T", "constraints": []}]);
    let after = normalize(&api(class(json!({"typeParameters": parameters})), stamped()), "").unwrap();
    let with = |unrecorded: Value| validate_comparison(&before, &after, &change(json!({"unrecorded": unrecorded, "unrecordedOnly": true})));
    let fact = |path: Value, side: &str| json!({"path": path, "side": side, "value": parameters});
    let code = |result: Result<Value, projections_engine::Failure>| result.unwrap_err()[0].code.clone();
    assert_eq!(code(with(json!([]))), "invalid-type");
    assert_eq!(code(with(json!([fact(json!([]), "after")]))), "invalid-type");
    assert_eq!(code(with(json!([fact(json!(["contract", -1]), "after")]))), "invalid-type");
    assert_eq!(
        code(with(json!([fact(json!(["contract", "typeParameters"]), "beside")]))),
        "invalid-type"
    );
    assert_eq!(
        code(with(json!([{"path": ["contract", "typeParameters"], "side": "after"}]))),
        "invalid-type"
    );
    let twice = json!([
        fact(json!(["contract", "typeParameters"]), "after"),
        fact(json!(["contract", "typeParameters"]), "after")
    ]);
    assert_eq!(code(with(twice)), "invalid-unrecorded");
    let positioned = json!([fact(json!(["contract", "typeParameters", 0]), "after")]);
    assert_eq!(code(with(positioned)), "inconsistent-unrecorded");
    let flag = |value: Value| {
        validate_comparison(
            &before,
            &after,
            &change(json!({"unrecorded": [fact(json!(["contract", "typeParameters"]), "after")], "unrecordedOnly": value})),
        )
    };
    assert_eq!(code(flag(json!(false))), "invalid-type");
}

#[test]
fn only_an_exact_change_with_unrecorded_facts_is_unrecorded_only() {
    let extraction = |id: &str, contract: Value, envelope: Value| {
        let mut extraction = api(contract, envelope);
        extraction["entities"][0]["id"] = json!(id);
        if id != "C" {
            extraction["entities"][0]["previousIds"] = json!(["C"]);
        }
        normalize(&extraction, "").unwrap()
    };
    let parameters = json!([{"name": "T", "constraints": []}]);
    let before = extraction("C", class(json!({})), json!({}));
    let renamed = extraction("D", class(json!({"typeParameters": parameters})), stamped());
    let unrecorded = json!([{"path": ["contract", "typeParameters"], "side": "after", "value": parameters}]);
    let declared = |extra: Value| {
        let mut change = json!({"id": "D", "collection": "entities", "before": ["C"], "after": ["D"], "status": "modified",
            "correspondence": "declared", "unrecorded": unrecorded});
        for (key, value) in extra.as_object().unwrap() {
            change[key] = value.clone();
        }
        json!({"protocolVersion": 0, "changes": [change], "steps": [{"changes": ["D"]}]})
    };
    assert!(validate_comparison(&before, &renamed, &declared(json!({}))).is_ok());
    let only = validate_comparison(&before, &renamed, &declared(json!({"unrecordedOnly": true}))).unwrap_err();
    assert_eq!(only[0].code, "unexpected-unrecorded");
    let added = json!({"protocolVersion": 0, "steps": [{"changes": ["C"]}], "changes": [
        {"id": "C", "collection": "entities", "before": [], "after": ["C"], "status": "added", "correspondence": "none", "unrecordedOnly": true}]});
    let empty = normalize(
        &json!({"protocolVersion": 0, "schema": "api/v0", "entities": [], "relationships": []}),
        "",
    )
    .unwrap();
    assert_eq!(
        validate_comparison(&empty, &before, &added).unwrap_err()[0].code,
        "unexpected-unrecorded"
    );
}

#[test]
fn a_comparison_cannot_hide_a_pair_that_differs_only_in_unrecorded_facts() {
    let before = normalize(&api(class(json!({})), json!({})), "").unwrap();
    let after = normalize(
        &api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), stamped()),
        "",
    )
    .unwrap();
    let nothing = json!({"protocolVersion": 0, "changes": [], "steps": []});
    assert_eq!(validate_comparison(&before, &after, &nothing).unwrap_err()[0].code, "hidden-change");
}

#[test]
fn a_split_never_carries_unrecorded_facts() {
    let before = normalize(&api(class(json!({})), json!({})), "").unwrap();
    let mut after = api(class(json!({})), json!({}));
    let second = {
        let mut entity = after["entities"][0].clone();
        entity["id"] = json!("D");
        entity
    };
    after["entities"][0]["previousIds"] = json!(["C"]);
    after["entities"][0]["id"] = json!("E");
    let mut second = second;
    second["previousIds"] = json!(["C"]);
    after["entities"].as_array_mut().unwrap().push(second);
    let after = normalize(&after, "").unwrap();
    let split = json!({"protocolVersion": 0, "steps": [{"changes": ["D"]}], "changes": [
        {"id": "D", "collection": "entities", "before": ["C"], "after": ["D", "E"], "status": "modified", "correspondence": "split",
         "unrecorded": [{"path": ["contract"], "side": "after", "value": {}}]}]});
    assert_eq!(
        validate_comparison(&before, &after, &split).unwrap_err()[0].code,
        "unexpected-unrecorded"
    );
}

#[test]
fn a_volatile_fact_that_differs_cannot_be_hidden() {
    let volatile = json!({"volatile": [{"path": "/data/contract/sealed"}]});
    let before = normalize(&api(class(json!({"sealed": false})), volatile.clone()), "").unwrap();
    let after = normalize(&api(class(json!({})), volatile), "").unwrap();
    let nothing = json!({"protocolVersion": 0, "changes": [], "steps": []});
    assert_eq!(validate_comparison(&before, &after, &nothing).unwrap_err()[0].code, "hidden-change");
}

#[test]
fn a_volatile_value_below_a_default_container_stays_within_its_variation() {
    let volatile = json!({"volatile": [{"path": "/data/contract/native/stamp"}]});
    let before = api(class(json!({"native": {}})), volatile.clone());
    let after = api(class(json!({"native": {"stamp": 1}})), volatile);
    let (old, new) = (
        Extraction::from_json(&before, "").unwrap(),
        Extraction::from_json(&after, "").unwrap(),
    );
    let assessment = Declarations::of(&old, &new).assess(old.entities()[0].view(), new.entities()[0].view(), None);
    assert!(assessment.residual.is_empty());
    assert!(assessment.unrecorded.is_empty());
    assert_eq!(assessment.varied.len(), 1);
    assert!(assessment.unchanged());
}

#[test]
fn unrecorded_facts_are_listed_in_order_of_path() {
    // The schema declares `static` before `abstract`; the change lists them by path.
    let mut before = api(class(json!({})), json!({}));
    before["entities"][0]["unrecorded"] = json!([["contract", "static"], ["contract", "abstract"]]);
    let after = api(class(json!({"static": true, "abstract": true})), stamped());
    let (unchanged, unrecorded, only) = compared(&before, &after);
    assert!(!unchanged && only);
    assert_eq!(unrecorded[0]["path"], json!(["contract", "abstract"]));
    assert_eq!(unrecorded[1]["path"], json!(["contract", "static"]));
}

#[test]
fn claimed_unrecorded_paths_are_sorted_by_key_then_position() {
    let before = normalize(&api(class(json!({})), json!({})), "").unwrap();
    let after = normalize(
        &api(class(json!({"typeParameters": [{"name": "T", "constraints": []}]})), stamped()),
        "",
    )
    .unwrap();
    let claimed = |paths: Vec<Value>| {
        let unrecorded: Vec<Value> = paths
            .into_iter()
            .map(|path| json!({"path": path, "side": "after", "value": 1}))
            .collect();
        validate_comparison(&before, &after, &change(json!({"unrecorded": unrecorded}))).unwrap_err()[0]
            .code
            .clone()
    };
    // Sorted, so read and then found not to be what the Engine computes.
    let sorted = vec![
        json!(["contract", "a"]),
        json!(["contract", "a", 0]),
        json!(["contract", 0]),
        json!(["contract", 1]),
    ];
    assert_eq!(claimed(sorted), "inconsistent-unrecorded");
    assert_eq!(claimed(vec![json!(["contract", 1]), json!(["contract", 0])]), "invalid-unrecorded");
    assert_eq!(
        claimed(vec![json!(["contract", 0]), json!(["contract", "a"])]),
        "invalid-unrecorded"
    );
    assert_eq!(
        claimed(vec![json!(["contract", "a"]), json!(["contract", 0])]),
        "inconsistent-unrecorded"
    );
    assert_eq!(
        claimed(vec![json!(["contract", "b"]), json!(["contract", "a"])]),
        "invalid-unrecorded"
    );
    assert_eq!(
        claimed(vec![json!(["contract", "a", 0]), json!(["contract", "a"])]),
        "invalid-unrecorded"
    );
}

#[test]
fn a_path_through_a_value_that_holds_no_facts_names_none() {
    let listed = api(class(json!({})), json!({"unrecorded": [["contract", "declaration", "kind"]]}));
    assert_eq!(failure(&listed).0, "unknown-fact");
}

#[test]
fn a_rerun_reports_differing_fluency_and_unrecorded_facts() {
    let plain = Extraction::from_json(&api(class(json!({})), json!({})), "").unwrap();
    let mut envelope = stamped();
    envelope["unrecorded"] = json!([["contract", "printed"]]);
    let mut stated = api(class(json!({})), envelope);
    stated["entities"][0]["unrecorded"] = json!([["contract", "sealed"]]);
    let stated = Extraction::from_json(&stated, "").unwrap();
    let variation = projections_engine::volatility::rerun(&plain, &stated, false);
    let paths: Vec<(Option<String>, String)> = variation
        .beyond
        .iter()
        .map(|beyond| (beyond.id.clone(), beyond.path.clone()))
        .collect();
    assert_eq!(
        paths,
        [
            (None, "/fluency".to_owned()),
            (None, "/unrecorded".to_owned()),
            (Some("C".to_owned()), "/unrecorded".to_owned())
        ]
    );
}

#[test]
fn a_schema_without_facts_names_none_in_unrecorded() {
    let graph = json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": [],
        "unrecorded": [["contract", "sealed"]]});
    assert_eq!(failure(&graph).0, "unknown-fact");
}

#[test]
fn a_fact_beside_a_protected_one_still_compares_by_the_rule() {
    // `printed` on one side only is set aside, and its siblings in `contract` compare as facts.
    let before = api(class(json!({"sealed": false})), json!({}));
    let parameters = json!([{"name": "T", "constraints": []}]);
    let after = api(
        class(json!({"printed": "declare class C<T> {}", "typeParameters": parameters})),
        stamped(),
    );
    assert_eq!(
        compared(&before, &after),
        (
            false,
            json!([{"path": ["contract", "typeParameters"], "side": "after", "value": parameters}]),
            true
        )
    );
}
