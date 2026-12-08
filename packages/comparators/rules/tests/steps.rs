//! Declarative step operations: steps `add` makes, sorted by `sort` keys of
//! any JSON type and placed among the others, ranking (ascending or
//! descending) and step summaries, and the errors for values of the wrong
//! type.

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

fn side(items: &[(&str, &str)]) -> Value {
    let entities: Vec<Value> = items
        .iter()
        .map(|(id, label)| json!({"id": id, "kind": "k", "label": label}))
        .collect();
    json!({"protocolVersion": 0, "schema": "architecture/v0", "entities": entities, "relationships": []})
}

/// Compares a revision where `a` changes, `b` goes and `d` and `e` arrive.
/// The baseline's steps are `[b] remove`, `[a] restructure`, `[d, e] add`.
fn compare(steps: &str, options: Value) -> Result<Value, String> {
    let text = format!("format: projections.comparator\nversion: 0\nsteps:\n{steps}");
    let comparator = Comparator::from_yaml(&text).unwrap_or_else(|failure| panic!("{failure:?}"));
    let before = side(&[("a", "A"), ("b", "B"), ("c", "C")]);
    let after = side(&[("a", "A2"), ("c", "C"), ("d", "D"), ("e", "E")]);
    comparator
        .compare(&before, &after, &options)
        .map(|comparison| comparison["steps"].clone())
        .map_err(|failure| failure[0].to_string())
}

fn steps(steps: &str, options: Value) -> Value {
    compare(steps, options).unwrap_or_else(|failure| panic!("{failure}"))
}

/// The order one step of every change has, sorted by `options.keys`.
fn sorted(keys: Value) -> Value {
    let found = steps(
        "  add:\n    - changes: 'true'\n      sort: options.keys[change.id]\n",
        json!({"keys": keys}),
    );
    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
    found[0]["changes"].clone()
}

#[test]
fn sort_keys_order_null_then_bools_numbers_strings_and_lists() {
    assert_eq!(
        sorted(json!({"a": [1, "x"], "b": 2, "d": false, "e": null})),
        json!(["e", "d", "b", "a"])
    );
    assert_eq!(sorted(json!({"a": "s", "b": [0], "d": 7, "e": true})), json!(["e", "d", "a", "b"]));
    assert_eq!(
        sorted(json!({"a": true, "b": false, "d": "z", "e": -1})),
        json!(["b", "a", "e", "d"])
    );
}

#[test]
fn sort_keys_of_one_type_compare_by_value() {
    assert_eq!(sorted(json!({"a": 3, "b": 1.5, "d": 1, "e": -0.5})), json!(["e", "d", "b", "a"]));
    // Strings by UTF-16 code units: U+1F600 is a surrogate pair, before U+FFFF.
    assert_eq!(
        sorted(json!({"a": "\u{ffff}", "b": "😀", "d": "b", "e": "B"})),
        json!(["e", "d", "b", "a"])
    );
    // Lists element by element, then the shorter first.
    assert_eq!(
        sorted(json!({"a": [2], "b": [1, 5], "d": [1, 5, 0], "e": []})),
        json!(["e", "b", "d", "a"])
    );
    // Sorting is stable: equal keys keep canonical order.
    assert_eq!(sorted(json!({"a": 1, "b": 1, "d": 0, "e": 1})), json!(["d", "a", "b", "e"]));
}

#[test]
fn unsigned_integers_sort_as_numbers() {
    let found = steps(
        "  add:\n    - changes: 'true'\n      sort: \"change.id == 'a' ? 0u : options.keys[change.id]\"\n",
        json!({"keys": {"b": 1, "d": -1, "e": 0.5}}),
    );
    assert_eq!(found, json!([{"changes": ["d", "a", "e", "b"]}]));
}

#[test]
fn a_sort_key_is_a_scalar_or_a_list_of_them() {
    let fails = |keys: Value| {
        compare(
            "  add:\n    - changes: 'true'\n      sort: options.keys[change.id]\n",
            json!({"keys": keys}),
        )
        .unwrap_err()
    };
    let message = "rules-evaluation at /steps/add/0/sort: Expected a sort key: null, a bool, a number, a string or a list of them";
    assert_eq!(fails(json!({"a": {}, "b": 1, "d": 1, "e": 1})), message);
    assert_eq!(fails(json!({"a": 1, "b": [1, {}], "d": 1, "e": 1})), message);
}

#[test]
fn a_selection_is_a_bool() {
    assert_eq!(
        compare("  add:\n    - changes: options.pick\n", json!({"pick": "yes"})).unwrap_err(),
        "rules-evaluation at /steps/add/0/changes: Expected a bool"
    );
    // Selecting nothing adds no step.
    assert_eq!(
        steps("  add:\n    - changes: options.pick\n      kind: add\n", json!({"pick": false})),
        json!([{"changes": ["b"], "kind": "remove"}, {"changes": ["a"], "kind": "restructure"}, {"changes": ["d", "e"], "kind": "add"}])
    );
}

#[test]
fn new_steps_go_where_their_place_says() {
    let place = |place: &str, id: &str| {
        steps(
            &format!("  add:\n    - changes: change.id == '{id}'\n      kind: add\n      place: '{place}'\n"),
            json!({}),
        )
    };
    let (remove, restructure, rest) = (
        json!({"changes": ["b"], "kind": "remove"}),
        json!({"changes": ["a"], "kind": "restructure"}),
        json!({"changes": ["e"], "kind": "add"}),
    );
    let new = json!({"changes": ["d"], "kind": "add"});
    assert_eq!(place("start", "d"), json!([new, remove, restructure, rest]));
    assert_eq!(place("end", "d"), json!([remove, restructure, rest, new]));
    assert_eq!(place("after:remove", "d"), json!([remove, new, restructure, rest]));
    assert_eq!(place("after:add", "d"), json!([remove, restructure, rest, new]));
    assert_eq!(place("before:restructure", "d"), json!([remove, new, restructure, rest]));
    assert_eq!(place("before:add", "d"), json!([remove, restructure, new, rest]));
    // A kind no step has: before none of them is last, after none of them first.
    let moved = json!({"changes": ["a"], "kind": "add"});
    let added = json!({"changes": ["d", "e"], "kind": "add"});
    assert_eq!(place("before:restructure", "a"), json!([remove, added, moved]));
    assert_eq!(place("after:restructure", "a"), json!([moved, remove, added]));
}

#[test]
fn a_new_steps_summary_may_be_null() {
    let found = steps(
        "  add:\n    - changes: change.status == 'added'\n      summary: \"size(members) > 1 ? 'all ' + members.map(m, m.id).join(', ') : null\"\n    - changes: change.id == 'a'\n      summary: \"size(members) > 1 ? 'many' : null\"\n",
        json!({}),
    );
    assert_eq!(
        found,
        json!([{"changes": ["b"], "kind": "remove"}, {"changes": ["d", "e"], "summary": "all d, e"}, {"changes": ["a"]}])
    );
}

fn ranked(rank: &str, descending: bool, ranks: Value) -> Result<Vec<String>, String> {
    let summary = "\"lead == null ? 'none' : lead.id\"";
    let found = compare(
        &format!("  rank: \"{rank}\"\n  descending: {descending}\n  summary: {summary}\n"),
        json!({"ranks": ranks}),
    )?;
    Ok(found
        .as_array()
        .unwrap()
        .iter()
        .map(|step| format!("{}:{}", step["kind"].as_str().unwrap(), step["summary"].as_str().unwrap()))
        .collect())
}

#[test]
fn steps_rank_by_their_least_ranked_change() {
    let rank = "options.ranks[change.id]";
    // A list ranks by its least number; an unranked step goes last.
    assert_eq!(
        ranked(rank, false, json!({"a": 1, "b": 2, "d": [5, 0.5], "e": null})).unwrap(),
        ["add:d", "restructure:a", "remove:b"]
    );
    assert_eq!(
        ranked(rank, false, json!({"a": 1, "b": 0.5, "d": null, "e": []})).unwrap(),
        ["remove:b", "restructure:a", "add:none"]
    );
    // An unsigned rank is a number too.
    assert_eq!(
        ranked(
            "change.id == 'a' ? 3u : options.ranks[change.id]",
            false,
            json!({"b": 2, "d": 4, "e": 5})
        )
        .unwrap(),
        ["remove:b", "restructure:a", "add:d"]
    );
}

#[test]
fn descending_ranks_put_the_highest_first_and_lead_with_it() {
    let rank = "options.ranks[change.id]";
    assert_eq!(
        ranked(rank, true, json!({"a": 1, "b": 2, "d": 3, "e": 4})).unwrap(),
        ["add:e", "remove:b", "restructure:a"]
    );
    assert_eq!(
        ranked(rank, false, json!({"a": 1, "b": 2, "d": 3, "e": 4})).unwrap(),
        ["restructure:a", "remove:b", "add:d"]
    );
    // Unranked steps still go last, and equal ranks keep the first member.
    assert_eq!(
        ranked(rank, true, json!({"a": null, "b": 2, "d": 3, "e": 3})).unwrap(),
        ["add:d", "remove:b", "restructure:none"]
    );
    assert_eq!(
        ranked(rank, false, json!({"a": null, "b": 2, "d": 3, "e": 3})).unwrap(),
        ["remove:b", "add:d", "restructure:none"]
    );
}

#[test]
fn a_rank_is_a_number_a_list_of_numbers_or_null() {
    let message = "rules-evaluation at /steps/rank: Expected a rank: a number, a list of numbers or null";
    for bad in [json!("x"), json!([1, "x"]), json!(true)] {
        assert_eq!(
            ranked("options.ranks[change.id]", false, json!({"a": 1, "b": bad, "d": 1, "e": 1})).unwrap_err(),
            message
        );
    }
}

fn graph(entities: &[(&str, &str)], relationships: &[(&str, &str, &str, &str)]) -> Value {
    let mut extraction = side(entities);
    extraction["relationships"] = relationships
        .iter()
        .map(|(id, label, from, to)| json!({"id": id, "kind": "uses", "label": label, "from": from, "to": to}))
        .collect();
    extraction
}

#[test]
fn new_steps_list_entities_before_relationships() {
    let comparator = Comparator::from_yaml("format: projections.comparator\nversion: 0\nsteps:\n  add:\n    - changes: 'true'\n").unwrap();
    // The relationship's ID sorts first, but entities come first.
    let after = graph(&[("y", "Y"), ("z", "Z")], &[("a", "R", "y", "z")]);
    let comparison = comparator.compare(&graph(&[], &[]), &after, &json!({})).unwrap();
    assert_eq!(comparison["steps"], json!([{"changes": ["y", "z", "a"]}]));
}

#[test]
fn pairs_the_rules_match_are_one_step_entities_first() {
    let comparator =
        Comparator::from_yaml("format: projections.comparator\nversion: 0\nidentity:\n  - name: label\n    key: item.label\n").unwrap();
    let before = graph(&[("y", "Y"), ("z1", "E")], &[("a1", "R", "z1", "y")]);
    let after = graph(&[("y", "Y"), ("z2", "E")], &[("a2", "R", "z2", "y")]);
    let comparison = comparator.compare(&before, &after, &json!({})).unwrap();
    assert_eq!(comparison["steps"], json!([{"changes": ["z2", "a2"], "kind": "restructure"}]));
}
