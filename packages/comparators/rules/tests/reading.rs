//! Reading a rules file: the shape each section must have, the errors for
//! what doesn't fit, function signatures and their dependency order, macro
//! mistakes, and tolerant reading for an editor.

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

fn rules(mut body: Value) -> Value {
    body["format"] = json!("projections.comparator");
    body["version"] = json!(0);
    body
}

/// The diagnostics of rules given as JSON, as `code at path: message`.
fn errors(body: Value) -> Vec<String> {
    raw_errors(rules(body))
}

fn raw_errors(file: Value) -> Vec<String> {
    match Comparator::new(&file) {
        Ok(_) => Vec::new(),
        Err(failure) => failure.iter().map(ToString::to_string).collect(),
    }
}

fn loads(body: Value) -> Comparator {
    Comparator::new(&rules(body)).unwrap_or_else(|failure| panic!("{failure:?}"))
}

fn extraction(entities: Value) -> Value {
    json!({"protocolVersion": 0, "schema": "architecture/v0", "entities": entities, "relationships": []})
}

fn entity(id: &str, label: &str) -> Value {
    json!({"id": id, "kind": "k", "label": label})
}

#[test]
fn a_rules_file_is_a_mapping_of_known_sections() {
    assert_eq!(raw_errors(json!([])), ["invalid-rules at /: Expected a mapping"]);
    assert_eq!(
        raw_errors(json!({"format": "other", "version": 1})),
        [
            "invalid-rules at /format: Expected `projections.comparator`",
            "invalid-rules at /version: Expected version 0"
        ]
    );
    assert_eq!(
        errors(json!({"extra": 1})),
        [
            "invalid-rules at /extra: Unknown field `extra`; expected one of $schema, format, version, description, defaults, checks, variables, functions, identity, classify, context, steps, groups, metadata"
        ]
    );
    assert_eq!(errors(json!({"description": "d", "$schema": "s"})), Vec::<String>::new());
}

#[test]
fn an_expression_is_a_string_of_valid_cel() {
    assert_eq!(
        errors(json!({"metadata": {"values": {"x": 1}}})),
        ["invalid-rules at /metadata/values/x: Expected a CEL expression"]
    );
    let invalid = |expression: &str| {
        let text = format!("format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: |-\n{expression}\n");
        match Comparator::from_yaml(&text) {
            Ok(_) => panic!("expected `{expression}` not to parse"),
            Err(failure) => failure.iter().map(ToString::to_string).collect::<Vec<_>>(),
        }
    };
    // Positions are the error's own, through the lines of a block.
    assert_eq!(
        invalid("      1 + )"),
        [
            "invalid-rules at /metadata/values/x: Line 6, column 11: Invalid CEL: Syntax error: mismatched input ')' expecting {'[', '{', '(', '.', '-', '!', 'true', 'false', 'null', NUM_FLOAT, NUM_INT, NUM_UINT, STRING, BYTES, IDENTIFIER}"
        ]
    );
    assert_eq!(
        invalid("      [1,\n        2 +\n        )]"),
        [
            "invalid-rules at /metadata/values/x: Line 8, column 9: Invalid CEL: Syntax error: mismatched input ')' expecting {'[', '{', '(', '.', '-', '!', 'true', 'false', 'null', NUM_FLOAT, NUM_INT, NUM_UINT, STRING, BYTES, IDENTIFIER}"
        ]
    );
}

#[test]
fn variables_are_a_list_of_uniquely_named_expressions() {
    assert_eq!(
        errors(json!({"variables": {"a": "1"}})),
        ["invalid-rules at /variables: Expected a list of `{name, expression}`"]
    );
    assert_eq!(
        errors(json!({"variables": [1]})),
        ["invalid-rules at /variables/0: Expected a mapping"]
    );
    assert_eq!(
        errors(json!({"variables": [{"name": "1a", "expression": "1"}]})),
        ["invalid-rules at /variables/0/name: Expected an identifier"]
    );
    assert_eq!(
        errors(json!({"variables": [{"name": "a", "expression": "1"}, {"name": "a", "expression": "2"}]})),
        ["invalid-rules at /variables/1/name: `variables.a` is already defined"]
    );
    // A section's variables can't take a file variable's name, but two
    // sections can use the same name.
    assert_eq!(
        errors(json!({
            "variables": [{"name": "a", "expression": "1"}],
            "metadata": {"variables": [{"name": "a", "expression": "2"}], "values": {}},
        })),
        ["invalid-rules at /metadata/variables/0/name: `variables.a` is already defined"]
    );
    let shared = loads(json!({
        "steps": {"variables": [{"name": "b", "expression": "1"}]},
        "metadata": {"variables": [{"name": "b", "expression": "2"}], "values": {"x": "variables.b"}},
    }));
    let comparison = shared.compare(&extraction(json!([])), &extraction(json!([])), &json!({})).unwrap();
    assert_eq!(comparison["metadata"], json!({"x": 2}));
}

#[test]
fn checks_are_a_list_with_optional_codes() {
    assert_eq!(errors(json!({"checks": {}})), ["invalid-rules at /checks: Expected a list"]);
    assert_eq!(errors(json!({"checks": [1]})), ["invalid-rules at /checks/0: Expected a mapping"]);
    assert_eq!(
        errors(json!({"checks": [{"assert": "true", "message": "'m'", "code": 1}]})),
        ["invalid-rules at /checks/0/code: Expected a diagnostic code"]
    );
    let check = |code: Option<&str>| {
        let mut check = json!({"assert": "options.ok", "message": "'not ok'"});
        if let Some(code) = code {
            check["code"] = json!(code);
        }
        let failure = loads(json!({"checks": [check]}))
            .compare(&extraction(json!([])), &extraction(json!([])), &json!({"ok": false}))
            .unwrap_err();
        failure[0].to_string()
    };
    assert_eq!(check(Some("unsupported-input")), "unsupported-input at /options: not ok");
    assert_eq!(check(None), "invalid-options at /options: not ok");
}

#[test]
fn identity_passes_are_named_and_match_by_key_or_claims() {
    let pass = |pass: Value| errors(json!({"identity": [pass]}));
    assert_eq!(errors(json!({"identity": {}})), ["invalid-rules at /identity: Expected a list"]);
    assert_eq!(pass(json!(1)), ["invalid-rules at /identity/0: Expected a mapping"]);
    assert_eq!(
        pass(json!({"key": "item.label"})),
        ["invalid-rules at /identity/0/name: Expected an identifier"]
    );
    assert_eq!(
        pass(json!({"name": "exact", "key": "item.label"})),
        ["invalid-rules at /identity/0/name: Identity pass `exact` is already defined (`exact` and `claims` are the default passes)"]
    );
    assert_eq!(
        errors(json!({"identity": [{"name": "a", "key": "item.label"}, {"name": "a", "key": "item.kind"}]})),
        ["invalid-rules at /identity/1/name: Identity pass `a` is already defined (`exact` and `claims` are the default passes)"]
    );
    assert_eq!(
        pass(json!({"name": "a", "collections": ["entities", "widgets"], "key": "item.label"})),
        ["invalid-rules at /identity/0/collections: Expected entities or relationships"]
    );
    for collections in [json!([]), json!("entities")] {
        assert_eq!(
            pass(json!({"name": "a", "collections": collections, "key": "item.label"})),
            ["invalid-rules at /identity/0/collections: Expected a list of collections"]
        );
    }
    assert_eq!(
        pass(json!({"name": "a", "collections": ["relationships"], "key": "item.from"})),
        Vec::<String>::new()
    );
    for both in [json!({"name": "a"}), json!({"name": "a", "key": "item.label", "claims": "[]"})] {
        assert_eq!(
            pass(both),
            ["invalid-rules at /identity/0: Expected exactly one of `key` or `claims`"]
        );
    }
}

#[test]
fn claims_connect_items_to_the_ids_they_name() {
    // An after item claims the before items listed in its data.
    let comparator = loads(json!({"identity": [{
        "name": "renamed",
        "collections": ["entities"],
        "claims": "side == 'after' && has(item.data.was) ? [item.data.was] : []",
    }]}));
    let before = extraction(json!([entity("old", "Old")]));
    let after = extraction(json!([{"id": "new", "kind": "k", "label": "New", "data": {"was": "old"}}]));
    let comparison = comparator.compare(&before, &after, &json!({})).unwrap();
    let changes = comparison["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_eq!(changes[0]["before"], json!(["old"]));
    assert_eq!(changes[0]["after"], json!(["new"]));
    assert_eq!(changes[0]["correspondence"], json!("declared"));

    let claims = |bad: Value| {
        loads(json!({"identity": [{"name": "c", "collections": ["entities"], "claims": "options.bad"}]}))
            .compare(&before, &after, &json!({"bad": bad}))
            .unwrap_err()[0]
            .to_string()
    };
    for bad in [json!("old"), json!([1])] {
        assert_eq!(
            claims(bad),
            "rules-evaluation at /identity/0/claims: Expected a list of IDs for old (in `options.bad`)"
        );
    }
}

#[test]
fn sections_are_mappings() {
    assert_eq!(errors(json!({"classify": 1})), ["invalid-rules at /classify: Expected a mapping"]);
    assert_eq!(errors(json!({"context": [1]})), ["invalid-rules at /context/0: Expected a mapping"]);
    assert_eq!(errors(json!({"metadata": 1})), ["invalid-rules at /metadata: Expected a mapping"]);
    assert_eq!(
        errors(json!({"metadata": {}})),
        ["invalid-rules at /metadata/values: Expected a mapping of keys to expressions"]
    );
    assert_eq!(
        errors(json!({"steps": {"add": [1]}})),
        ["invalid-rules at /steps/add/0: Expected a mapping"]
    );
}

#[test]
fn steps_are_an_expression_a_value_or_a_plan() {
    assert_eq!(
        errors(json!({"steps": {"value": "[]", "rank": "1"}})),
        ["invalid-rules at /steps/rank: Unknown field `rank`; expected one of variables, value"]
    );
    assert_eq!(
        errors(json!({"steps": {"rank": "1", "sort": "1"}})),
        ["invalid-rules at /steps/sort: Unknown field `sort`; expected one of variables, add, rank, descending, summary"]
    );
    assert_eq!(
        errors(json!({"steps": {"descending": "yes"}})),
        ["invalid-rules at /steps/descending: Expected true or false"]
    );
    assert_eq!(
        errors(json!({"steps": {"add": [{"changes": "true", "kind": "move"}]}})),
        ["invalid-rules at /steps/add/0/kind: Expected remove, restructure or add"]
    );
    for place in ["middle", "before:widget", "after:", "start:add", "beside:add"] {
        assert_eq!(
            errors(json!({"steps": {"add": [{"changes": "true", "place": place}]}})),
            ["invalid-rules at /steps/add/0/place: Expected start, end, before:<kind> or after:<kind>"],
            "{place}"
        );
    }
    assert_eq!(
        errors(json!({"steps": {"add": [{"changes": "true", "place": 1}]}})),
        ["invalid-rules at /steps/add/0/place: Expected start, end, before:<kind> or after:<kind>"]
    );
    for place in ["start", "end", "before:add", "after:remove"] {
        assert_eq!(
            errors(json!({"steps": {"add": [{"changes": "true", "place": place}]}})),
            Vec::<String>::new()
        );
    }
}

#[test]
fn functions_are_a_mapping_of_identifiers() {
    assert_eq!(
        errors(json!({"functions": []})),
        ["invalid-rules at /functions: Expected a mapping of names to functions"]
    );
    assert_eq!(
        errors(json!({"functions": {"1f": {"body": "1"}}})),
        ["invalid-rules at /functions/1f: Expected an identifier"]
    );
    assert_eq!(
        errors(json!({"functions": {"f": 1}})),
        ["invalid-rules at /functions/f: Expected a mapping"]
    );
}

#[test]
fn function_signatures_name_parameters_and_types() {
    let function = |function: Value| errors(json!({"functions": {"f": function}}));
    assert_eq!(
        function(json!({"params": {"n": "int"}, "body": "1"})),
        ["invalid-rules at /functions/f/params: Expected a list"]
    );
    assert_eq!(
        function(json!({"params": [1], "body": "1"})),
        ["invalid-rules at /functions/f/params/0: Expected a name or `{name, type}`"]
    );
    assert_eq!(
        function(json!({"params": [{"name": "n", "type": 1}], "body": "1"})),
        ["invalid-rules at /functions/f/params/0/type: Expected a type"]
    );
    assert_eq!(
        function(json!({"params": [{"name": "n", "type": "Widget"}], "body": "1"})),
        ["invalid-rules at /functions/f/params/0/type: Unknown type `Widget`"]
    );
    for name in [json!("variables"), json!("1n"), json!({"type": "int"})] {
        let param = if name.is_object() { name.clone() } else { json!({"name": name}) };
        assert_eq!(
            function(json!({"params": [param], "body": "1"})),
            ["invalid-rules at /functions/f/params/0: Expected an identifier other than `variables`"],
            "{name}"
        );
    }
    assert_eq!(
        function(json!({"params": ["variables"], "body": "1"})),
        ["invalid-rules at /functions/f/params/0: Expected an identifier other than `variables`"]
    );
    assert_eq!(
        function(json!({"returns": "Widget", "body": "1"})),
        ["invalid-rules at /functions/f/returns: Unknown type `Widget`"]
    );
    assert_eq!(
        function(json!({"returns": 1, "body": "1"})),
        ["invalid-rules at /functions/f/returns: Expected a type"]
    );
    // A typed parameter is checked where it is used.
    assert_eq!(
        function(json!({"params": [{"name": "n", "type": "string"}], "body": "n + 1"})),
        ["invalid-rules at /functions/f/body: No overload for `+` on (string, int)"]
    );
}

#[test]
fn functions_cannot_recurse() {
    assert_eq!(
        errors(json!({"functions": {"f": {"params": ["n"], "body": "n > 0 ? f(n - 1) : 0"}}})),
        ["invalid-rules at /functions/f: `f` calls itself; functions can't recurse"]
    );
    assert_eq!(
        errors(json!({"functions": {
            "a": {"body": "b()"},
            "b": {"body": "c()"},
            "c": {"body": "a()"},
            "d": {"body": "1"},
        }})),
        ["invalid-rules at /functions: These functions call each other in a cycle: a, b, c"]
    );
}

#[test]
fn macro_arguments_have_their_shapes() {
    let first = |expression: &str| -> String {
        errors(json!({"metadata": {"values": {"x": expression}}}))
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("expected `{expression}` to fail"))
    };
    let at = |message: &str| format!("invalid-rules at /metadata/values/x: {message}");
    assert_eq!(
        first("match('a', {?'a': optional.of(1)}, 2)"),
        at("`match` entries are `key: value`")
    );
    assert_eq!(first("match('a', [1], 2)"), at("`match` takes a map literal: `{key: value, …}`"));
    assert_eq!(first("cond(1, 2)"), at("`cond` takes a map literal: `{key: value, …}`"));
    assert_eq!(
        first("cond({true: 1})"),
        at("`cond` takes a map of conditions and a default: `cond({condition: value, …}, default)`")
    );
    assert_eq!(
        first("cond({true: 1}, 2, 3)"),
        at("`cond` takes a map of conditions and a default: `cond({condition: value, …}, default)`")
    );
    assert_eq!(
        first("collect({true: 1}, 2)"),
        at("`collect` takes one map of conditions: `collect({condition: value, …})`")
    );
    assert_eq!(first("collect([true])"), at("`collect` takes a map literal: `{key: value, …}`"));
    assert_eq!(
        first("template('a', {}, 1)"),
        at("`template` takes a string literal and, optionally, a map of fields")
    );
    for text in ["template()", "template(1)", "template(options.x, {})"] {
        assert_eq!(
            first(text),
            at("`template` takes a string literal: `template('… {name} …', {'name': value})`"),
            "{text}"
        );
    }
    assert_eq!(
        first("template('{a}', [1])"),
        at("`template` takes a map literal: `{key: value, …}`")
    );
    assert_eq!(first("template('{a}', {'a': 1, 'a': 2})"), at("The field `a` appears twice"));
    assert_eq!(
        first("template('{a}', {'a': 1, 2: 3})"),
        at("A `template` field name is a string literal")
    );
}

#[test]
fn collect_with_no_conditions_is_an_empty_list() {
    let comparator = loads(json!({"metadata": {"values": {"x": "collect({})", "y": "collect({}) + [1]"}}}));
    let comparison = comparator
        .compare(&extraction(json!([])), &extraction(json!([])), &json!({}))
        .unwrap();
    assert_eq!(comparison["metadata"], json!({"x": [], "y": [1]}));
}

#[test]
fn the_canonical_form_ignores_layout_and_comments() {
    let text = "# A comment\nformat: projections.comparator\nversion: 0\nmetadata:\n  values: {x: '1'}\n";
    assert_eq!(
        Comparator::from_yaml(text).unwrap().canonical(),
        "{\"format\":\"projections.comparator\",\"metadata\":{\"values\":{\"x\":\"1\"}},\"version\":0}"
    );
}

#[test]
fn compare_reads_the_rules_and_compares() {
    let text = "format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    n: size(after.entities)\n";
    let after = extraction(json!([entity("a", "A")]));
    let comparison = projections_comparator_rules::compare(text, &extraction(json!([])), &after, &json!({})).unwrap();
    assert_eq!(comparison["metadata"], json!({"n": 1}));
    let failure = projections_comparator_rules::compare("format: other\n", &after, &after, &json!({})).unwrap_err();
    assert_eq!(failure[0].code, "invalid-rules");
}

#[cfg(feature = "editing")]
mod editing {
    use projections_comparator_rules::rules::{Rules, environment};
    use projections_comparator_rules::yaml;

    const TEXT: &str = "format: projections.comparator
version: 0
metadata:
  values:
    broken: '1 +'
    number: 2
    fine: size(after.entities)
";

    #[test]
    fn tolerant_reading_keeps_what_doesnt_compile_as_null() {
        let document = yaml::parse(TEXT).unwrap();
        let reading = Rules::read(&document, &environment(), true);
        let errors: Vec<String> = reading.errors.iter().map(|error| error.path.clone()).collect();
        assert_eq!(errors, ["/metadata/values/broken", "/metadata/values/number"]);
        let values: Vec<(String, String, String)> = reading
            .rules
            .metadata
            .as_ref()
            .unwrap()
            .values
            .iter()
            .map(|(key, expression)| (key.clone(), expression.source.clone(), expression.location.path.clone()))
            .collect();
        assert_eq!(
            values,
            [
                ("broken".to_owned(), "null".to_owned(), "/metadata/values/broken".to_owned()),
                (
                    "fine".to_owned(),
                    "size(after.entities)".to_owned(),
                    "/metadata/values/fine".to_owned()
                ),
                ("number".to_owned(), "null".to_owned(), "/metadata/values/number".to_owned()),
            ]
        );
        // The placeholders are positioned where the values are.
        let positions: Vec<Option<usize>> = reading
            .rules
            .metadata
            .as_ref()
            .unwrap()
            .values
            .iter()
            .map(|(_, expression)| expression.location.position.map(|position| position.line))
            .collect();
        assert_eq!(positions, [Some(5), Some(7), Some(6)]);
        // Every CEL value as written, whether or not it compiles.
        let sites: Vec<(String, String)> = reading.sites.iter().map(|site| (site.path.clone(), site.source.clone())).collect();
        assert_eq!(
            sites,
            [
                ("/metadata/values/broken".to_owned(), "1 +".to_owned()),
                ("/metadata/values/fine".to_owned(), "size(after.entities)".to_owned()),
            ]
        );
    }

    #[test]
    fn strict_reading_drops_what_doesnt_compile() {
        let document = yaml::parse(TEXT).unwrap();
        let reading = Rules::read(&document, &environment(), false);
        assert_eq!(reading.errors.len(), 2);
        let keys: Vec<&str> = reading
            .rules
            .metadata
            .as_ref()
            .unwrap()
            .values
            .iter()
            .map(|(key, _)| key.as_str())
            .collect();
        assert_eq!(keys, ["fine"]);
        assert_eq!(reading.sites.len(), 2);
    }
}

#[test]
fn functions_cannot_take_library_or_cel_names() {
    for name in ["json", "size", "matches", "_helper", "collect"] {
        assert_eq!(
            errors(json!({"functions": {name: {"body": "1"}}})),
            [format!(
                "invalid-rules at /functions/{name}: `{name}` is a CEL or library function, or a macro"
            )],
            "{name}"
        );
    }
}
