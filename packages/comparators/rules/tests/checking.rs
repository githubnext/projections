//! The load-time checker: what it reports about expressions it can tell are
//! wrong (unknown names, fields and functions, operators and calls on the
//! wrong types, sections of the wrong type) and what it lets through, and the
//! types it reasons with.

use projections_comparator_rules::Comparator;
use projections_comparator_rules::types::{self, Ty, assignable, join};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The diagnostics of rules given as JSON (so without line numbers), as
/// `code at path: message`; none when they load.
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

fn clean(expression: &str) {
    assert_eq!(about(expression), Vec::<String>::new(), "{expression}");
}

#[test]
fn operators_need_operands_they_have_an_overload_for() {
    assert_eq!(about("b'x' + 1"), ["No overload for `+` on (bytes, int)"]);
    assert_eq!(about("1u + 1"), ["No overload for `+` on (uint, int)"]);
    clean("1u + 2u");
    clean("b'a' + b'b'");
    clean("[1] + ['a']");
    assert_eq!(about("1.5 - 'a'"), ["No overload for `-` on (double, string)"]);
    assert_eq!(about("'a' * 'b'"), ["No overload for `*` on (string, string)"]);
    assert_eq!(about("1 % 2.0"), ["No overload for `%` on (int, double)"]);
    clean("7 / 2");
    clean("7.0 / 2.0 - options.x");
    assert_eq!(about("[1] < [2]"), ["No overload for `<` on (list<int>, list<int>)"]);
    assert_eq!(about("1 >= 'a'"), ["No overload for `>=` on (int, string)"]);
    assert_eq!(about("'a' <= {}"), ["No overload for `<=` on (string, {})"]);
    clean("1 < 2.0 && 'a' > 'b' && true <= false && b'a' < b'b' && 1u > 0.5");
}

#[test]
fn conditions_and_indexes_need_their_types() {
    assert_eq!(about("1 ? 'a' : 'b'"), ["A condition must be a bool, not int"]);
    clean("options.x ? 'a' : 'b'");
    assert_eq!(about("[1, 2]['a']"), ["A list index must be an int, not string"]);
    clean("[1, 2][0u] + [1, 2][1]");
    clean("[1, 2][options.i]");
}

#[test]
fn literals_have_their_types() {
    // Each literal's type shows in the message about using it wrongly.
    assert_eq!(about("b'' + 1u"), ["No overload for `+` on (bytes, uint)"]);
    clean("null.x + b'' + 1u");
    assert_eq!(
        about("{'a': 1, 'b': 'x'} + 1"),
        ["No overload for `+` on ({a: int, b: string}, int)"]
    );
    assert_eq!(about("{1: 'a'} + 1"), ["No overload for `+` on (map<int, string>, int)"]);
    assert_eq!(about("optional.of(1) + 1"), ["No overload for `+` on (optional<int>, int)"]);
    assert_eq!(about("int + 1"), ["No overload for `+` on (type, int)"]);
    // A list's element type is the join of its items'; an empty list's is open.
    assert_eq!(about("[1, null] + 1"), ["No overload for `+` on (list<int>, int)"]);
    assert_eq!(about("[] + 1"), ["No overload for `+` on (list<dyn>, int)"]);
    assert_eq!(about("[1, 'a'][0] + 1"), Vec::<String>::new());
}

#[test]
fn a_message_literal_is_unknown_to_the_checker() {
    // Struct literals parse but name no type the rules have: the checker
    // lets them through and they fail when they run.
    let rules = json!({"format": "projections.comparator", "version": 0,
        "metadata": {"values": {"x": "Point{x: 1 > 0 ? 1 : 2}"}}});
    let comparator = Comparator::new(&rules).unwrap();
    let extraction = json!({"protocolVersion": 0, "schema": "architecture/v0", "entities": [], "relationships": []});
    let failure = comparator.compare(&extraction, &extraction, &json!({})).unwrap_err();
    assert_eq!(failure[0].code, "rules-evaluation");
    assert_eq!(failure[0].path, "/metadata/values/x");
    assert!(failure[0].message.contains("Point"), "{}", failure[0].message);
}

#[test]
fn optional_map_entries_are_checked_by_their_values() {
    // `?key: optional` holds the optional's value, and makes a map, not a record.
    assert_eq!(
        about("{?'a': optional.of(1)} + 1"),
        ["No overload for `+` on (map<string, int>, int)"]
    );
    assert_eq!(about("{?'a': 1} + 1"), ["No overload for `+` on (map<string, int>, int)"]);
    assert_eq!(
        about("{'a': 1, ?'b': optional.of(2)}.a + 'x'"),
        ["No overload for `+` on (int, string)"]
    );
}

#[test]
fn variables_are_selected_by_name() {
    let rules = |value: &str| errors(json!({"variables": [{"name": "limit", "expression": "3"}], "metadata": {"values": {"x": value}}}));
    assert_eq!(rules("variables.limit + 1"), Vec::<String>::new());
    assert_eq!(
        rules("variables.limit + 'a'"),
        ["invalid-rules at /metadata/values/x: No overload for `+` on (int, string)"]
    );
    // `has()` on a declared variable is a bool.
    assert_eq!(
        rules("has(variables.limit) + 1"),
        ["invalid-rules at /metadata/values/x: No overload for `+` on (bool, int)"]
    );
    assert_eq!(
        rules("variables.limt"),
        ["invalid-rules at /metadata/values/x: Undeclared variable `variables.limt`; did you mean `variables.limit`?"]
    );
    assert_eq!(
        rules("has(variables.somethingelse)"),
        ["invalid-rules at /metadata/values/x: Undeclared variable `variables.somethingelse`"]
    );
    assert_eq!(rules("variables"), ["invalid-rules at /metadata/values/x: Use `variables.<name>`"]);
    // A comprehension variable named `variables` hides them.
    assert_eq!(
        rules("[{'limit': 'a'}].map(variables, variables.limit + 1)"),
        ["invalid-rules at /metadata/values/x: No overload for `+` on (string, int)"]
    );
}

#[test]
fn undeclared_names_are_errors_with_suggestions() {
    assert_eq!(about("aftr"), ["Undeclared reference `aftr`; did you mean `after`?"]);
    assert_eq!(about("zzzzzz"), ["Undeclared reference `zzzzzz`"]);
    // Comprehension variables are candidates too.
    assert_eq!(
        about("[1].map(count, cont)"),
        ["Undeclared reference `cont`; did you mean `count`?"]
    );
    // Type names are values.
    clean("type(1) == int && type('a') == string && type([]) == list && type(null) == null_type && type(1u) == uint");
    clean("type(1.0) == double && type(true) == bool && type(b'') == bytes && type({}) == map && type(int) == type && dyn(1) == 1");
}

#[test]
fn fields_are_checked_on_records_objects_and_optionals() {
    assert_eq!(about("{'abc': 1}.abd"), ["No field `abd` on {abc: int}; did you mean `abc`?"]);
    assert_eq!(about("{'a': 1}.wxyz"), ["No field `wxyz` on {a: int}"]);
    // `has()` asks rather than assumes.
    clean("has({'a': 1}.b)");
    assert_eq!(about("has({'a': 1}.a) + 1"), ["No overload for `+` on (bool, int)"]);
    assert_eq!(
        about("after.entitys"),
        ["No field `entitys` on Extraction; did you mean `entities`?"]
    );
    assert_eq!(
        about("optional.of(after).entities"),
        ["`entities` is selected from an optional<Extraction>; use `.?entities` or `.orValue(...)`"]
    );
    assert_eq!(about("(1).x"), ["int has no fields; `x` can't be selected"]);
    assert_eq!(about("'a'.x"), ["string has no fields; `x` can't be selected"]);
    // Map values, types and unknowns have any field.
    clean("options.a.b");
    clean("{1: 'a'}.b + 'c'");
    clean("int.x");
    clean("null.x");
}

#[test]
fn comprehensions_bind_their_variables_by_the_range() {
    // Over a list, the item; over a map, its key; over a record, a string key.
    assert_eq!(about("[1].map(x, x + 'a')"), ["No overload for `+` on (int, string)"]);
    assert_eq!(about("{1: 'a'}.map(k, k + 'a')"), ["No overload for `+` on (int, string)"]);
    assert_eq!(about("{'a': 1}.map(k, k + 1)"), ["No overload for `+` on (string, int)"]);
    assert_eq!(about("{'a': 1}.exists(k, k == 'a') + 1"), ["No overload for `+` on (bool, int)"]);
    // The accumulator's type comes from its steps.
    assert_eq!(about("[1, 2].map(x, x * 2) + 1"), ["No overload for `+` on (list<int>, int)"]);
    assert_eq!(about("[1, 2].filter(x, x > 1)[0] + 'a'"), ["No overload for `+` on (int, string)"]);
    // Errors inside a comprehension are reported once.
    assert_eq!(about("[1].all(x, x + 'a' > 0)"), ["No overload for `+` on (int, string)"]);
}

#[test]
fn library_and_rules_functions_check_their_arguments() {
    assert_eq!(about("json(1, 2)"), ["`json` takes 1 argument, not 2"]);
    assert_eq!(about("lists.zip([1])"), ["`lists.zip` takes 2 arguments, not 1"]);
    assert_eq!(about("ids.key(1)"), ["Argument 1 of `ids.key` is int, not string"]);
    assert_eq!(
        about("lists.zip(1, 'a')"),
        [
            "Argument 1 of `lists.zip` is int, not list<dyn>",
            "Argument 2 of `lists.zip` is string, not list<dyn>"
        ]
    );
    let function = |value: &str| {
        errors(json!({
            "functions": {"twice": {"params": [{"name": "n", "type": "int"}], "returns": "int", "body": "n * 2"}},
            "metadata": {"values": {"x": value}},
        }))
    };
    assert_eq!(function("twice(2) + 1"), Vec::<String>::new());
    assert_eq!(
        function("twice(2) + 'a'"),
        ["invalid-rules at /metadata/values/x: No overload for `+` on (int, string)"]
    );
    assert_eq!(
        function("twice()"),
        ["invalid-rules at /metadata/values/x: `twice` takes 1 argument, not 0"]
    );
    assert_eq!(
        function("twice(1, 2)"),
        ["invalid-rules at /metadata/values/x: `twice` takes 1 argument, not 2"]
    );
    assert_eq!(
        function("(2).twice()"),
        [
            "invalid-rules at /metadata/values/x: `twice` is a function, not a method",
            "invalid-rules at /metadata/values/x: `twice` takes 1 argument, not 0",
        ]
    );
    assert_eq!(
        function("twice('a')"),
        ["invalid-rules at /metadata/values/x: Argument 1 of `twice` is string, not int"]
    );
}

#[test]
fn matches_is_an_error_when_the_file_loads() {
    // The interpreter is built without CEL's regular expressions, so a call to `matches` would fail at evaluation.
    let matches = "`matches()` is not available: rules have no regular expressions; test text with `startsWith`, \
                   `endsWith`, `contains`, `charAt`, `substring`, `size` or `in` a list";
    assert_eq!(about("'a'.matches('^a')"), [matches]);
    assert_eq!(about("matches('a', '^a')"), [matches]);
    assert_eq!(
        errors(json!({"classify": {"summary": "item.label.matches('^a') ? 'A.' : 'B.'"}})),
        [format!("invalid-rules at /classify/summary: {matches}")]
    );
}

#[test]
fn unknown_functions_are_errors_and_cel_functions_are_not() {
    assert_eq!(about("jsno(1)"), ["Undeclared function `jsno`; did you mean `json`?"]);
    assert_eq!(about("frobnicate(1)"), ["Undeclared function `frobnicate`"]);
    assert_eq!(about("'a'.frobnicate()"), ["Undeclared function `frobnicate`"]);
    // CEL's own functions the checker has no signature for are dynamic.
    clean("math.bitAnd(1, 2) + 'a'");
    // A rules function is a candidate too.
    let found = errors(json!({
        "functions": {"label": {"body": "'x'"}},
        "metadata": {"values": {"x": "labl()"}},
    }));
    assert_eq!(
        found,
        ["invalid-rules at /metadata/values/x: Undeclared function `labl`; did you mean `label`?"]
    );
}

#[test]
fn cel_functions_have_result_types() {
    assert_eq!(about("'abc'.reverse() + 1"), ["No overload for `+` on (string, int)"]);
    assert_eq!(about("[1].reverse() + 1"), ["No overload for `+` on (list<int>, int)"]);
    clean("reverse('abc') + 1");
    assert_eq!(about("[].flatten() + 1"), ["No overload for `+` on (list<dyn>, int)"]);
    assert_eq!(about("[[1]].flatten() + 1"), ["No overload for `+` on (list<int>, int)"]);
    assert_eq!(about("[1].flatten() + 1"), ["No overload for `+` on (list<dyn>, int)"]);
    assert_eq!(about("optional.of(1).value() + 'a'"), ["No overload for `+` on (int, string)"]);
    assert_eq!(about("optional.of(1).orValue(2) + 'a'"), ["No overload for `+` on (int, string)"]);
    assert_eq!(
        about("optional.of(1).or(optional.of(2)) + 1"),
        ["No overload for `+` on (optional<int>, int)"]
    );
    assert_eq!(about("optional.none() + 1"), ["No overload for `+` on (optional<dyn>, int)"]);
    // On what isn't an optional, they are dynamic.
    clean("options.x.value() + options.x.orValue(1) + 'a'");
}

#[test]
fn a_function_returns_its_declared_type() {
    let declared = |returns: &str, body: &str| errors(json!({"functions": {"f": {"params": ["n"], "returns": returns, "body": body}}}));
    assert_eq!(
        declared("int", "'a'"),
        ["invalid-rules at /functions/f/body: `f` returns string, not the declared int"]
    );
    assert_eq!(declared("int", "n"), Vec::<String>::new());
    assert_eq!(declared("list<string>", "[]"), Vec::<String>::new());
    assert_eq!(
        declared("map<string, int>", "{'a': 'b'}"),
        ["invalid-rules at /functions/f/body: `f` returns {a: string}, not the declared map<string, int>"]
    );
    assert_eq!(declared("map<string, int>", "{'a': 1}"), Vec::<String>::new());
    assert_eq!(declared("optional<int>", "optional.of(1)"), Vec::<String>::new());
    assert_eq!(
        declared("optional<int>", "optional.of('a')"),
        ["invalid-rules at /functions/f/body: `f` returns optional<string>, not the declared optional<int>"]
    );
}

#[test]
fn match_values_may_be_integers() {
    let rules = json!({"format": "projections.comparator", "version": 0, "functions": {"word": {
        "params": [{"name": "n", "type": "int", "values": [1, 2]}],
        "returns": "string",
        "body": "match(n, {1: 'one', 3: 'three'}, '')",
    }}});
    let comparator = Comparator::new(&rules).unwrap();
    let warnings: Vec<String> = comparator.warnings().iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "match-values at /functions/word/body: `n` is never 3: its declared values are 1, 2",
            "match-values at /functions/word/body: The `match` on `n` leaves 2 to its default",
        ]
    );
}

#[test]
fn sections_need_values_of_their_types() {
    assert_eq!(
        errors(json!({"checks": [{"assert": "true", "message": "1"}]})),
        ["invalid-rules at /checks/0/message: Expected a string, not int"]
    );
    assert_eq!(
        errors(json!({"checks": [{"assert": "1", "message": "'m'", "path": "['x']"}]})),
        [
            "invalid-rules at /checks/0/assert: Expected a bool, not int",
            "invalid-rules at /checks/0/path: Expected a string, not list<string>",
        ]
    );
    assert_eq!(
        errors(json!({"checks": [{"assert": "options.ok", "message": "options.m", "path": "'/options/ok'"}]})),
        Vec::<String>::new()
    );
    assert_eq!(
        errors(json!({"identity": [{"name": "named", "claims": "'a'"}]})),
        ["invalid-rules at /identity/0/claims: Claims must be a list of IDs, not string"]
    );
    assert_eq!(
        errors(json!({"identity": [{"name": "named", "claims": "[item.label]"}]})),
        Vec::<String>::new()
    );
    assert_eq!(
        errors(json!({"steps": "1"})),
        ["invalid-rules at /steps: Steps must be a list of steps, not int"]
    );
    assert_eq!(errors(json!({"steps": "[]"})), Vec::<String>::new());
}

#[test]
fn a_rank_is_a_number_or_a_list_of_numbers() {
    let rank = |rank: &str| errors(json!({"steps": {"rank": rank}}));
    for fine in ["1", "1.5", "2u", "[1, 2]", "[]", "[options.x]", "null", "options.x"] {
        assert_eq!(rank(fine), Vec::<String>::new(), "{fine}");
    }
    assert_eq!(
        rank("'a'"),
        ["invalid-rules at /steps/rank: A rank must be a number, a list of numbers or null, not string"]
    );
    assert_eq!(
        rank("['a']"),
        ["invalid-rules at /steps/rank: A rank must be a number, a list of numbers or null, not list<string>"]
    );
    assert_eq!(
        rank("true"),
        ["invalid-rules at /steps/rank: A rank must be a number, a list of numbers or null, not bool"]
    );
}

#[test]
fn types_parse_from_signatures() {
    assert_eq!(types::parse("optional<int>"), Ok(Ty::Optional(Box::new(Ty::Int))));
    assert_eq!(
        types::parse(" list< map<string, Entity> > "),
        Ok(types::list(types::map(Ty::String, Ty::Object("Entity"))))
    );
    assert_eq!(types::parse("Widget"), Err("Unknown type `Widget`".to_owned()));
    assert_eq!(types::parse("list<Widget>"), Err("Unknown type `Widget`".to_owned()));
    assert_eq!(types::parse("map<string>"), Err("Expected map<K, V>, not `map<string>`".to_owned()));
}

#[test]
fn types_display_as_written() {
    let shown: Vec<String> = [
        Ty::Dyn,
        Ty::Never,
        Ty::Null,
        Ty::Bool,
        Ty::Int,
        Ty::UInt,
        Ty::Double,
        Ty::String,
        Ty::Bytes,
        Ty::Type,
        types::list(Ty::Int),
        types::map(Ty::String, Ty::Bool),
        Ty::Object("Change"),
        Ty::Record(BTreeMap::from([("a".to_owned(), Ty::Int), ("b".to_owned(), Ty::String)])),
        Ty::Record(BTreeMap::new()),
        Ty::Optional(Box::new(Ty::Double)),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        shown,
        [
            "dyn",
            "dyn",
            "null",
            "bool",
            "int",
            "uint",
            "double",
            "string",
            "bytes",
            "type",
            "list<int>",
            "map<string, bool>",
            "Change",
            "{a: int, b: string}",
            "{}",
            "optional<double>",
        ]
    );
}

#[test]
fn types_join_to_the_least_type_both_are() {
    let map = types::map;
    assert_eq!(
        join(&map(Ty::String, Ty::Int), &map(Ty::String, Ty::Null)),
        map(Ty::String, Ty::Int)
    );
    assert_eq!(join(&map(Ty::String, Ty::Int), &map(Ty::Int, Ty::Int)), map(Ty::Dyn, Ty::Int));
    assert_eq!(
        join(&Ty::Optional(Box::new(Ty::Never)), &Ty::Optional(Box::new(Ty::Int))),
        Ty::Optional(Box::new(Ty::Int))
    );
    let item = Ty::Object("Item");
    for (a, b) in [
        ("Entity", "Relationship"),
        ("Relationship", "Entity"),
        ("Item", "Entity"),
        ("Relationship", "Item"),
    ] {
        assert_eq!(join(&Ty::Object(a), &Ty::Object(b)), item, "{a} {b}");
    }
    assert_eq!(join(&Ty::Object("Entity"), &Ty::Object("Change")), Ty::Dyn);
    assert_eq!(join(&Ty::Int, &Ty::String), Ty::Dyn);
}

#[test]
fn types_are_assignable_only_where_they_fit() {
    let map = types::map;
    assert!(assignable(&map(Ty::String, Ty::Int), &map(Ty::String, Ty::Dyn)));
    assert!(!assignable(&map(Ty::Int, Ty::Int), &map(Ty::String, Ty::Int)));
    assert!(!assignable(&map(Ty::String, Ty::String), &map(Ty::String, Ty::Int)));
    assert!(assignable(&Ty::Optional(Box::new(Ty::Int)), &Ty::Optional(Box::new(Ty::Dyn))));
    assert!(!assignable(&Ty::Optional(Box::new(Ty::Int)), &Ty::Optional(Box::new(Ty::String))));
    let record = Ty::Record(BTreeMap::from([("a".to_owned(), Ty::Int)]));
    assert!(assignable(&record, &map(Ty::String, Ty::Int)));
    assert!(!assignable(&record, &map(Ty::String, Ty::String)));
    assert!(!assignable(&record, &map(Ty::Int, Ty::Int)));
    // An object is a map of strings to anything.
    assert!(assignable(&Ty::Object("Entity"), &map(Ty::String, Ty::Dyn)));
    assert!(!assignable(&Ty::Object("Entity"), &map(Ty::String, Ty::String)));
    assert!(!assignable(&Ty::Object("Entity"), &map(Ty::Int, Ty::Dyn)));
    assert!(assignable(&Ty::Object("Entity"), &Ty::Object("Item")));
    assert!(assignable(&Ty::Object("Item"), &Ty::Object("Relationship")));
    assert!(!assignable(&Ty::Object("Change"), &Ty::Object("Item")));
}

#[cfg(feature = "editing")]
#[test]
fn scopes_record_what_each_expression_can_see() {
    use projections_comparator_rules::rules::{Rules, environment};
    use projections_comparator_rules::{check, yaml};
    let text = "format: projections.comparator
version: 0
variables:
  - name: limit
    expression: '3'
functions:
  twice:
    params: [{name: n, type: int}]
    body: n * 2
metadata:
  values:
    x: twice(variables.limit)
";
    let rules = Rules::parse(&yaml::parse(text).unwrap(), &environment()).unwrap();
    let scopes = check::scopes(&rules);
    let names = |path: &str| -> Vec<(String, String)> {
        scopes[path]
            .names()
            .iter()
            .map(|(name, ty)| (name.clone(), ty.to_string()))
            .collect()
    };
    let body = names("/functions/twice/body");
    assert!(body.contains(&("n".to_owned(), "int".to_owned())), "{body:?}");
    assert!(
        !body.iter().any(|(name, _)| name == "variables.limit" || name == "changes"),
        "{body:?}"
    );
    let value = names("/metadata/values/x");
    assert!(value.contains(&("variables.limit".to_owned(), "int".to_owned())), "{value:?}");
    assert!(value.contains(&("changes".to_owned(), "list<Change>".to_owned())), "{value:?}");
    assert!(!value.iter().any(|(name, _)| name == "n"), "{value:?}");
    assert_eq!(names("/variables/0/expression").len(), 5);
}

/// The messages about one metadata value, read with its position: the
/// expression starts at line 5, column 9.
fn placed(expression: &str) -> Vec<String> {
    let text = format!("format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    x: \"{expression}\"\n");
    match Comparator::from_yaml(&text) {
        Ok(_) => Vec::new(),
        Err(failure) => failure.into_iter().map(|diagnostic| diagnostic.message).collect(),
    }
}

#[test]
fn a_call_is_placed_at_its_name() {
    assert_eq!(
        placed("jsno(1)"),
        ["Line 5, column 9: Undeclared function `jsno`; did you mean `json`?"]
    );
    assert_eq!(
        placed("1 + jsno(1)"),
        ["Line 5, column 13: Undeclared function `jsno`; did you mean `json`?"]
    );
    assert_eq!(
        placed("[1] + lists.zip([1])"),
        ["Line 5, column 21: `lists.zip` takes 2 arguments, not 1"]
    );
    assert_eq!(placed("'a'.frobnicate()"), ["Line 5, column 13: Undeclared function `frobnicate`"]);
    // Where the name isn't right before the parenthesis, the parenthesis.
    assert_eq!(placed("json (1, 2)"), ["Line 5, column 14: `json` takes 1 argument, not 2"]);
}

#[test]
fn records_join_field_by_field_or_become_maps() {
    let record = |fields: &[(&str, Ty)]| Ty::Record(fields.iter().map(|(key, ty)| (key.to_string(), ty.clone())).collect());
    let map = types::map;
    // The same fields: a record, each field joined.
    assert_eq!(
        join(
            &record(&[("a", Ty::Int), ("b", Ty::Null)]),
            &record(&[("a", Ty::Null), ("b", Ty::String)])
        ),
        record(&[("a", Ty::Int), ("b", Ty::String)])
    );
    // Other fields: a map of strings to the join of every field.
    assert_eq!(
        join(&record(&[("a", Ty::Int)]), &record(&[("b", Ty::Int)])),
        map(Ty::String, Ty::Int)
    );
    assert_eq!(
        join(&record(&[("a", Ty::Int)]), &record(&[("b", Ty::String)])),
        map(Ty::String, Ty::Dyn)
    );
    // With a map, either way round.
    assert_eq!(
        join(&record(&[("a", Ty::Int)]), &map(Ty::String, Ty::Null)),
        map(Ty::String, Ty::Int)
    );
    assert_eq!(
        join(&map(Ty::String, Ty::Int), &record(&[("a", Ty::Int)])),
        map(Ty::String, Ty::Int)
    );
    assert_eq!(join(&map(Ty::Int, Ty::Int), &record(&[("a", Ty::String)])), map(Ty::Dyn, Ty::Dyn));
    // As the checker sees list literals.
    assert_eq!(
        about("[{'a': 1}, {'a': null}][0].a + 'x'"),
        ["No overload for `+` on (int, string)"]
    );
    assert_eq!(
        about("[{'a': 1}, {'b': 2}] + 1"),
        ["No overload for `+` on (list<map<string, int>>, int)"]
    );
}
