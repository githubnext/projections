//! The standard library as rules call it: `json`, the `ids`, `maps`, `lists`,
//! `graph`, `prose`, `findings` and `generated` functions, the errors each
//! reports for values it can't take, and how values cross between CEL and
//! JSON (metadata values, variables).

use cel::Value as Cel;
use projections_comparator_rules::Comparator;
use projections_comparator_rules::library::{self, generated_only};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

fn extraction(entities: Value, relationships: Value) -> Value {
    json!({"protocolVersion": 0, "schema": "architecture/v0", "entities": entities, "relationships": relationships})
}

fn empty() -> Value {
    extraction(json!([]), json!([]))
}

fn comparator(body: &str) -> Comparator {
    Comparator::from_yaml(&format!("format: projections.comparator\nversion: 0\n{body}")).unwrap_or_else(|failure| panic!("{failure:?}"))
}

/// One metadata value, `x`, under `options`.
fn compare_value(expression: &str, options: Value) -> Result<Value, String> {
    let body = format!("metadata:\n  values:\n    x: |-\n      {expression}\n");
    comparator(&body)
        .compare(&empty(), &empty(), &options)
        .map(|comparison| comparison["metadata"]["x"].clone())
        .map_err(|failure| failure.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))
}

fn value(expression: &str) -> Value {
    compare_value(expression, json!({})).unwrap_or_else(|failure| panic!("{failure}"))
}

/// The diagnostic a metadata value that fails at run time reports.
fn failure(expression: &str, options: Value) -> String {
    match compare_value(expression, options) {
        Ok(value) => panic!("expected `{expression}` to fail, got {value}"),
        Err(failure) => failure,
    }
}

/// A library function, called directly.
fn call(name: &str, args: &[Cel]) -> Result<Cel, String> {
    (library::function(name).unwrap().run.unwrap())(args)
}

fn text(value: &str) -> Cel {
    Cel::String(Arc::new(value.to_owned()))
}

fn list(items: Vec<Cel>) -> Cel {
    Cel::List(Arc::new(items))
}

#[test]
fn json_writes_scalars_as_javascript_does() {
    assert_eq!(value("json(null)"), json!("null"));
    assert_eq!(value("json(true) + json(false)"), json!("truefalse"));
    assert_eq!(value("json(-2)"), json!("-2"));
    assert_eq!(value("json(3u)"), json!("3"));
    assert_eq!(value("json(1.5)"), json!("1.5"));
    assert_eq!(value("json(100.0)"), json!("100"));
    assert_eq!(value("json(1e21)"), json!("1e+21"));
    assert_eq!(value("json('say \"hi\"\\n')"), json!("\"say \\\"hi\\\"\\n\""));
    // NaN and the infinities have no JSON form; JavaScript writes null.
    assert_eq!(value("json(double('NaN'))"), json!("null"));
    assert_eq!(value("json(double('Infinity'))"), json!("null"));
    assert_eq!(value("json(-double('Infinity'))"), json!("null"));
}

#[test]
fn json_writes_lists_and_maps_without_spaces() {
    assert_eq!(value("json([])"), json!("[]"));
    assert_eq!(value("json({})"), json!("{}"));
    assert_eq!(value("json([1, 'a', [true, null]])"), json!("[1,\"a\",[true,null]]"));
    assert_eq!(value("json({'b': 1, 'a': {'c': [2, 3]}})"), json!("{\"a\":{\"c\":[2,3]},\"b\":1}"));
}

#[test]
fn json_puts_array_index_keys_first_in_numeric_order() {
    // Array indices are canonical decimal integers below 2^32 - 1: "01" and
    // "4294967295" are not, so they sort with the other keys, by code point.
    let written = value("json({'b': 0, '10': 1, '1': 2, '0': 3, '01': 4, '4294967295': 5, '4294967294': 6, 'a': 7, '-1': 8, '2': 9})");
    assert_eq!(
        written,
        json!("{\"0\":3,\"1\":2,\"2\":9,\"10\":1,\"4294967294\":6,\"-1\":8,\"01\":4,\"4294967295\":5,\"a\":7,\"b\":0}")
    );
}

#[test]
fn json_rejects_values_json_cannot_hold() {
    let options = json!({});
    assert_eq!(
        failure("json({1: 'a'})", options.clone()),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: Error executing function 'json': json() needs string keys (in `json({1: 'a'})`)"
    );
    assert_eq!(
        failure("json(b'x')", options.clone()),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: Error executing function 'json': json() takes JSON values (in `json(b'x')`)"
    );
    // Inside a list or a map too.
    assert!(failure("json([1, b'x'])", options.clone()).contains("json() takes JSON values"));
    assert!(failure("json({'a': [b'x']})", options).contains("json() takes JSON values"));
}

#[test]
fn library_functions_check_how_many_arguments_they_get() {
    assert_eq!(call("json", &[]).unwrap_err(), "expected 1 arguments, got 0");
    assert_eq!(call("lists.zip", &[list(vec![])]).unwrap_err(), "expected 2 arguments, got 1");
    assert_eq!(call("json", &[Cel::Int(1)]).unwrap(), text("1"));
}

#[test]
fn ids_key_sorts_ids_in_utf16_order() {
    assert_eq!(value("ids.key('a')"), json!("0061"));
    assert_eq!(value("ids.key('')"), json!(""));
    // An astral character is two UTF-16 code units.
    assert_eq!(value("ids.key('a😀')"), json!("0061d83dde00"));
    // By code point U+FFFF comes before U+1F600; in UTF-16 it comes after.
    assert_eq!(
        value("['\\uffff', '😀', 'b'].sortBy(x, ids.key(x))"),
        json!(["b", "😀", "\u{ffff}"])
    );
    assert_eq!(call("ids.key", &[Cel::Int(1)]).unwrap_err(), "ids.key takes a string");
}

#[test]
fn maps_from_entries_keeps_the_last_value_for_a_key() {
    assert_eq!(value("maps.fromEntries([['a', 1], ['b', 2], ['a', 3]])"), json!({"a": 3, "b": 2}));
    assert_eq!(
        value("maps.keys(maps.fromEntries([['b', 1], ['a', 2], ['b', 3]]))"),
        json!(["a", "b"])
    );
    assert_eq!(
        call("maps.fromEntries", &[text("x")]).unwrap_err(),
        "maps.fromEntries takes a list of [key, value] pairs"
    );
    assert_eq!(
        call("maps.fromEntries", &[list(vec![list(vec![text("a")])])]).unwrap_err(),
        "maps.fromEntries takes a list of [key, value] pairs"
    );
    assert_eq!(
        call("maps.fromEntries", &[list(vec![text("a")])]).unwrap_err(),
        "maps.fromEntries takes a list of [key, value] pairs"
    );
    assert_eq!(
        call("maps.fromEntries", &[list(vec![list(vec![Cel::Int(1), text("a")])])]).unwrap_err(),
        "maps.fromEntries needs string keys"
    );
}

#[test]
fn maps_keys_needs_a_map_with_string_keys() {
    assert_eq!(call("maps.keys", &[list(vec![])]).unwrap_err(), "maps.keys takes a map");
    let numbered = Cel::from(HashMap::from([(1i64, text("a"))]));
    assert_eq!(call("maps.keys", &[numbered]).unwrap_err(), "maps.keys needs string keys");
}

#[test]
fn list_functions_need_lists() {
    assert_eq!(value("lists.zip([1, 2, 3], ['a', 'b'])"), json!([[1, "a"], [2, "b"]]));
    assert_eq!(
        call("lists.zipLongest", &[list(vec![]), text("x")]).unwrap_err(),
        "lists.zipLongest takes two lists"
    );
    assert_eq!(
        call("lists.zipLongest", &[text("x"), list(vec![])]).unwrap_err(),
        "lists.zipLongest takes two lists"
    );
    assert_eq!(call("lists.enumerate", &[text("x")]).unwrap_err(), "lists.enumerate takes a list");
    assert_eq!(
        call("lists.zip", &[text("x"), list(vec![])]).unwrap_err(),
        "lists.zip takes two lists"
    );
    assert_eq!(
        call("lists.zip", &[list(vec![]), text("x")]).unwrap_err(),
        "lists.zip takes two lists"
    );
}

#[test]
fn graph_functions_read_a_side_and_string_ids() {
    let body = "metadata:\n  values:\n    x: graph.entity(options.side, options.id)\n    y: graph.children(options.side, options.id, 'calls')\n    z: graph.relationship('after', 'a>b')\n";
    let compare = |options: Value| {
        let entities = json!([{"id": "a", "kind": "k", "label": "A"}, {"id": "b", "kind": "k", "label": "B"}]);
        let relationships = json!([{"id": "a>b", "kind": "calls", "from": "a", "to": "b"}]);
        let side = extraction(entities, relationships);
        comparator(body)
            .compare(&side, &side, &options)
            .map(|comparison| comparison["metadata"].clone())
            .map_err(|failure| failure[0].to_string())
    };
    assert_eq!(
        compare(json!({"side": "after", "id": "a"})).unwrap(),
        json!({"x": {"id": "a", "kind": "k", "label": "A", "data": {}}, "y": ["b"],
            "z": {"id": "a>b", "kind": "calls", "from": "a", "to": "b", "data": {}}})
    );
    assert_eq!(
        compare(json!({"side": "sideways", "id": "a"})).unwrap_err(),
        "rules-evaluation at /metadata/values/x: Line 5, column 8: Error executing function 'entity': side must be `before` or `after`, not String(\"sideways\") (in `graph.entity(options.side, options.id)`)"
    );
    assert_eq!(
        compare(json!({"side": "before", "id": 1})).unwrap_err(),
        "rules-evaluation at /metadata/values/x: Line 5, column 8: Error executing function 'entity': id must be a string (in `graph.entity(options.side, options.id)`)"
    );
    let related = "metadata:\n  values:\n    y: graph.parents('after', options.id, options.kind)\n";
    let fails = |options: Value| {
        comparator(related).compare(&empty(), &empty(), &options).unwrap_err()[0]
            .message
            .clone()
    };
    assert_eq!(
        fails(json!({"id": 1, "kind": "calls"})),
        "Line 5, column 8: Error executing function 'parents': id must be a string (in `graph.parents('after', options.id, options.kind)`)"
    );
    assert_eq!(
        fails(json!({"id": "a", "kind": 1})),
        "Line 5, column 8: Error executing function 'parents': kind must be a string (in `graph.parents('after', options.id, options.kind)`)"
    );
}

#[test]
fn graph_algorithms_need_lists_of_strings_and_pairs() {
    let nodes = list(vec![text("a"), text("b")]);
    assert_eq!(
        call("graph.depths", &[text("a"), list(vec![])]).unwrap_err(),
        "nodes must be a list of strings"
    );
    assert_eq!(
        call("graph.depths", &[list(vec![Cel::Int(1)]), list(vec![])]).unwrap_err(),
        "nodes must be a list of strings"
    );
    assert_eq!(
        call("graph.depths", &[nodes.clone(), text("a")]).unwrap_err(),
        "edges must be a list of [from, to] pairs"
    );
    assert_eq!(
        call("graph.components", &[nodes.clone(), list(vec![list(vec![text("a")])])]).unwrap_err(),
        "edges must be a list of [from, to] pairs"
    );
    assert_eq!(
        call("graph.components", &[nodes, list(vec![list(vec![text("a"), Cel::Int(2)])])]).unwrap_err(),
        "an edge must be a list of strings"
    );
}

#[test]
fn prose_numbers_group_their_whole_digits_in_threes() {
    assert_eq!(value("prose.number(25000)"), json!("25,000"));
    assert_eq!(value("prose.number(999)"), json!("999"));
    assert_eq!(value("prose.number(-1234567)"), json!("-1,234,567"));
    assert_eq!(value("prose.number(1234.5)"), json!("1,234.5"));
    assert_eq!(value("prose.number(1000000u)"), json!("1,000,000"));
    assert_eq!(
        call("prose.number", &[Cel::String(Arc::new("1".into()))]).unwrap_err(),
        "prose.number takes a finite number"
    );
    assert_eq!(
        call("prose.number", &[Cel::Float(f64::INFINITY)]).unwrap_err(),
        "prose.number takes a finite number"
    );
}

#[test]
fn prose_escapes_backticks_and_backslashes() {
    assert_eq!(value("prose.code('a`b\\\\c')"), json!("`a\\`b\\\\c`"));
    assert_eq!(value("prose.escape('plain')"), json!("plain"));
    assert_eq!(value("prose.escape('`x`')"), json!("\\`x\\`"));
    assert_eq!(call("prose.code", &[Cel::Int(1)]).unwrap_err(), "prose.code takes a string");
    assert_eq!(call("prose.escape", &[Cel::Int(1)]).unwrap_err(), "prose.escape takes a string");
}

#[test]
fn findings_classify_needs_a_finding() {
    assert_eq!(
        failure("findings.classify([], ['low'])", json!({})),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: Error executing function 'classify': findings.classify needs at least one finding (in `findings.classify([], ['low'])`)"
    );
}

#[test]
fn generated_only_holds_only_for_matched_changes_it_knows() {
    let change = |correspondence: &str, id: &str| {
        let mut fields: HashMap<String, Cel> = HashMap::new();
        fields.insert("id".into(), text(id));
        fields.insert("collection".into(), text("entities"));
        fields.insert("correspondence".into(), text(correspondence));
        let mut varied: HashMap<String, Cel> = HashMap::new();
        varied.insert("path".into(), text("/data/hash"));
        varied.insert("within".into(), Cel::Bool(false));
        varied.insert("generated".into(), Cel::Bool(true));
        varied.insert("because".into(), list(vec![text("version")]));
        fields.insert("varied".into(), list(vec![Cel::from(varied)]));
        Cel::from(fields)
    };
    let residual = HashMap::from([(("entities".to_owned(), "a".to_owned()), false)]);
    let parts = list(vec![text("version")]);
    let only = |change: Cel| generated_only(&residual, &[change, parts.clone()]).unwrap();
    assert_eq!(only(change("exact", "a")), Cel::Bool(true));
    assert_eq!(only(change("declared", "a")), Cel::Bool(true));
    // Not one-to-one, or not among the matched changes.
    assert_eq!(only(change("split", "a")), Cel::Bool(false));
    assert_eq!(only(change("exact", "b")), Cel::Bool(false));
}

#[test]
fn generated_only_runs_once_changes_are_matched() {
    let body = "checks:\n  - assert: generated.only(baseline.changes[0], [])\n    message: \"'no'\"\n";
    let entities = |label: &str| extraction(json!([{"id": "a", "kind": "k", "label": label}]), json!([]));
    let failure = comparator(body).compare(&entities("A"), &entities("B"), &json!({})).unwrap_err();
    assert_eq!(
        failure[0].to_string(),
        "rules-evaluation at /checks/0/assert: Line 4, column 13: Error executing function 'only': generated.only reads a change, once changes are matched (in `generated.only(baseline.changes[0], [])`)"
    );
}

#[test]
fn metadata_values_become_json() {
    assert_eq!(value("7u"), json!(7));
    assert_eq!(value("2.5"), json!(2.5));
    assert_eq!(value("{'a': [1u, 0.5]}"), json!({"a": [1, 0.5]}));
    let options = json!({});
    assert_eq!(
        failure("double('NaN')", options.clone()),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: NaN is not a JSON number (in `double('NaN')`)"
    );
    assert_eq!(
        failure("{1: 'a'}", options.clone()),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: JSON object keys must be strings (in `{1: 'a'}`)"
    );
    assert_eq!(
        failure("b'x'", options),
        "rules-evaluation at /metadata/values/x: Line 6, column 7: Bytes has no JSON form (in `b'x'`)"
    );
}

#[test]
fn variables_hold_maps_with_any_key_and_other_values() {
    let body = "metadata:
  variables:
    - name: ints
      expression: \"{1: 'one', 2: 'two'}\"
    - name: bools
      expression: \"{true: 'yes', false: 'no'}\"
    - name: uints
      expression: \"{1u: 'first'}\"
    - name: count
      expression: 3u
    - name: some
      expression: optional.of(5)
    - name: none
      expression: optional.none()
  values:
    x: \"[variables.ints[2], variables.bools[false], variables.uints[1u]]\"
    y: variables.count + 1u
    z: variables.some.value() + variables.none.orValue(10)
";
    let comparison = comparator(body).compare(&empty(), &empty(), &json!({})).unwrap();
    assert_eq!(comparison["metadata"], json!({"x": ["two", "no", "first"], "y": 4, "z": 15}));
}

#[test]
fn graph_depths_are_longest_paths_from_the_roots() {
    // `a` reaches `c` directly and through `b`: the longer path counts.
    assert_eq!(
        value("graph.depths(['a', 'b', 'c'], [['a', 'b'], ['b', 'c'], ['a', 'c']])"),
        json!({"a": 0, "b": 1, "c": 2})
    );
    // A self-loop is ignored, so `a` is still a root.
    assert_eq!(value("graph.depths(['a', 'b'], [['a', 'a'], ['a', 'b']])"), json!({"a": 0, "b": 1}));
    // Edges from or to unknown nodes are ignored.
    assert_eq!(
        value("graph.depths(['a', 'b', 'c'], [['x', 'b'], ['a', 'b'], ['b', 'c'], ['c', 'y']])"),
        json!({"a": 0, "b": 1, "c": 2})
    );
}

#[test]
fn graph_components_group_connected_nodes() {
    assert_eq!(
        value("graph.components(['a', 'b', 'c', 'd', 'e'], [['d', 'b'], ['c', 'e'], ['e', 'b'], ['a', 'x']])"),
        json!([["a"], ["b", "c", "d", "e"]])
    );
}

#[test]
fn the_extractions_items_always_carry_data() {
    let body = "metadata:\n  values:\n    x: \"after.entities.map(e, e.data)\"\n    y: \"before.relationships.map(r, r.data)\"\n";
    let entities = json!([{"id": "a", "kind": "k", "label": "A"}, {"id": "b", "kind": "k", "label": "B", "data": {"n": 1}}]);
    let relationships = json!([{"id": "a>b", "kind": "calls", "from": "a", "to": "b"}]);
    let side = extraction(entities, relationships);
    let comparison = comparator(body).compare(&side, &side, &json!({})).unwrap();
    assert_eq!(comparison["metadata"], json!({"x": [{}, {"n": 1}], "y": [{}]}));
}

#[test]
fn change_of_maps_each_item_to_its_change_by_collection_and_side() {
    let body = "metadata:\n  values:\n    x: changeOf\n";
    let before = extraction(
        json!([{"id": "a", "kind": "k", "label": "A"}, {"id": "b", "kind": "k", "label": "B"}]),
        json!([{"id": "a>b", "kind": "calls", "from": "a", "to": "b"}]),
    );
    let after = extraction(
        json!([{"id": "a", "kind": "k", "label": "A2"}, {"id": "c", "kind": "k", "label": "C"}]),
        json!([{"id": "a>c", "kind": "calls", "from": "a", "to": "c"}]),
    );
    let comparison = comparator(body).compare(&before, &after, &json!({})).unwrap();
    assert_eq!(
        comparison["metadata"]["x"],
        json!({
            "entities": {"before": {"a": "a", "b": "b"}, "after": {"a": "a", "c": "c"}},
            "relationships": {"before": {"a>b": "a>b"}, "after": {"a>c": "a>c"}},
        })
    );
}

#[test]
fn each_call_costs_one_unit_plus_the_size_of_its_result() {
    let cost = |expression: &str| {
        let body = format!("metadata:\n  values:\n    x: \"{expression}\"\n");
        comparator(&body)
            .compare_with(&empty(), &empty(), &json!({}), projections_comparator_rules::DEFAULT_BUDGET)
            .unwrap()
            .1
    };
    let base = cost("1");
    // An int has no size: the call costs one unit.
    assert_eq!(cost("size([1, 2, 3])") - base, 1);
    // A list of three: one unit and three.
    assert_eq!(cost("[1, 2] + [3]") - base, 4);
    // Two calls: `string` makes "1" (one unit and one), `_+_` makes "1abcd"
    // (one unit and five bytes).
    assert_eq!(cost("string(1) + 'abcd'") - base, (1 + 1) + (1 + 5));
}
