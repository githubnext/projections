//! The checker's knowledge of CEL's own functions: the type each returns,
//! shown by the operator it can't then be used with, and how it resolves
//! names, identity items and near misses.

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

/// The diagnostics of rules given as JSON, as `code at path: message`.
fn errors(mut rules: Value) -> Vec<String> {
    rules["format"] = json!("projections.comparator");
    rules["version"] = json!(0);
    match Comparator::new(&rules) {
        Ok(_) => Vec::new(),
        Err(failure) => failure.iter().map(ToString::to_string).collect(),
    }
}

/// The messages about one metadata value.
fn about(expression: &str) -> Vec<String> {
    errors(json!({"metadata": {"values": {"x": expression}}}))
        .into_iter()
        .map(|error| {
            error
                .strip_prefix("invalid-rules at /metadata/values/x: ")
                .unwrap_or_else(|| panic!("{error}"))
                .to_owned()
        })
        .collect()
}

#[test]
fn cels_functions_return_their_types() {
    for (expression, types) in [
        ("size('a') + 'b'", "(int, string)"),
        ("type(1) + 1", "(type, int)"),
        ("int('1') + 'a'", "(int, string)"),
        ("uint(1) + 1", "(uint, int)"),
        ("double(1) + 1", "(double, int)"),
        ("string(1) + 1", "(string, int)"),
        ("bool('true') + 1", "(bool, int)"),
        ("bytes('a') + 1", "(bytes, int)"),
        ("dyn(1) + 'a'", "(int, string)"),
        ("'abc'.contains('a') + 1", "(bool, int)"),
        ("'abc'.trim() + 1", "(string, int)"),
        ("'abc'.indexOf('a') + 'b'", "(int, string)"),
        ("'a,b'.split(',') + 1", "(list<string>, int)"),
        ("['a'].join(',') + 1", "(string, int)"),
        ("[1].distinct() + 1", "(list<int>, int)"),
        ("lists.range(3) + 1", "(list<int>, int)"),
        ("math.greatest(1, 2) + 'a'", "(int, string)"),
        ("math.least([1.5]) + 'a'", "(double, string)"),
        ("math.abs(-1) + 'a'", "(int, string)"),
        ("math.sqrt(4) + 'a'", "(double, string)"),
    ] {
        assert_eq!(about(expression), [format!("No overload for `+` on {types}")], "{expression}");
    }
}

#[test]
fn flattening_an_empty_list_leaves_its_element_type_open() {
    // Joined with a list of ints, an empty list's flattening takes their type.
    assert_eq!(
        about("[[].flatten(), [1]][0] + 'a'"),
        ["No overload for `+` on (list<int>, string)"]
    );
}

#[test]
fn a_call_on_an_undeclared_name_reports_the_name() {
    assert_eq!(about("nothing.size() + 1"), ["Undeclared reference `nothing`"]);
}

#[test]
fn an_identity_pass_sees_the_item_type_of_its_collections() {
    let item = |collections: Value| errors(json!({"identity": [{"name": "a", "collections": collections, "key": "item + 1"}]}));
    let message = |ty: &str| vec![format!("invalid-rules at /identity/0/key: No overload for `+` on ({ty}, int)")];
    assert_eq!(item(json!(["entities"])), message("Entity"));
    assert_eq!(item(json!(["relationships"])), message("Relationship"));
    assert_eq!(item(json!(["entities", "relationships"])), message("Item"));
}

#[test]
fn a_near_miss_of_a_long_name_is_suggested() {
    let variable = |reference: &str| {
        errors(json!({"metadata": {
            "variables": [{"name": "threshold", "expression": "1"}],
            "values": {"x": reference},
        }}))
    };
    // Three edits from a nineteen-character name: within a third of its length.
    assert_eq!(
        variable("variables.thresh"),
        ["invalid-rules at /metadata/values/x: Undeclared variable `variables.thresh`; did you mean `variables.threshold`?"]
    );
    assert_eq!(
        variable("variables.other"),
        ["invalid-rules at /metadata/values/x: Undeclared variable `variables.other`"]
    );
}

#[test]
fn operators_return_their_types() {
    for (expression, types) in [
        ("-size('a') + 'b'", "(int, string)"),
        ("(1 == 1) + 1", "(bool, int)"),
        ("(1 != 1) + 1", "(bool, int)"),
        ("(1 in [1]) + 1", "(bool, int)"),
        // An index's type is the container's element type.
        ("{1: 'a'}[1] + 1", "(string, int)"),
        ("{'a': 1, 'b': 2}['a'] + 'x'", "(int, string)"),
        ("lookup['before'] + 1", "(Side, int)"),
        // An optional index wraps it.
        ("[1][?0] + 1", "(optional<int>, int)"),
        ("{1: 'a'}[?1] + 1", "(optional<string>, int)"),
        ("{'a': 1}[?'a'] + 1", "(optional<dyn>, int)"),
        ("{'a': 1}.?a + 1", "(optional<dyn>, int)"),
    ] {
        assert_eq!(about(expression), [format!("No overload for `+` on {types}")], "{expression}");
    }
}
