//! Structural rules: reading a rules file, where every problem names its place.

use projections_comparator_rules::structural::Rules;

fn file(sections: &str) -> String {
    format!("format: projections.rules\nversion: 0\n{sections}")
}

/// A file with one rule, `r`, whose body and other fields are `rest`.
fn rule(rest: &str) -> String {
    file(&format!(
        "rules:\n  - id: r\n    description: d\n    enforcement: required\n    {rest}\n"
    ))
}

/// The problems a file has, each as its path and message (without the line
/// and column), sorted.
fn problems(text: &str) -> Vec<(String, String)> {
    let failure = match Rules::from_yaml(text) {
        Ok(_) => panic!("expected the rules not to load:\n{text}"),
        Err(failure) => failure,
    };
    let mut out: Vec<(String, String)> = failure
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code, "invalid-rules");
            let message = match diagnostic.message.strip_prefix("Line ") {
                Some(rest) => rest.split_once(": ").expect("a position").1.to_owned(),
                None => diagnostic.message.clone(),
            };
            (diagnostic.path.clone(), message)
        })
        .collect();
    out.sort();
    out
}

fn expect(text: &str, expected: &[(&str, &str)]) {
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(path, message)| ((*path).to_owned(), (*message).to_owned()))
        .collect();
    expected.sort();
    assert_eq!(problems(text), expected, "{text}");
}

fn loads(text: &str) {
    if let Err(failure) = Rules::from_yaml(text) {
        panic!("{failure:?}\n{text}");
    }
}

#[test]
fn a_file_that_is_not_a_mapping_is_one_problem() {
    expect("- rules\n", &[("", "Expected a mapping")]);
}

#[test]
fn misshapen_sections_are_each_named() {
    expect(
        &file("selectors: {entities: [], relationships: 3}\ntables: []\nrules: {}\n"),
        &[
            ("/selectors/entities", "Expected a mapping of selectors"),
            ("/selectors/relationships", "Expected a mapping of selectors"),
            ("/tables", "Expected a mapping of tables"),
            ("/rules", "Expected a list of rules"),
        ],
    );
}

#[test]
fn selector_names_are_unique_across_entities_and_relationships() {
    expect(
        &file(
            "selectors:\n  entities: {a: {description: A., kind: x}, b: {description: B., kind: x}}\n  relationships: {a: {description: A., kind: y}}\nrules: []\n",
        ),
        &[(
            "/selectors/relationships/a",
            "`a` names an entity selector too; selector names are unique across both",
        )],
    );
}

#[test]
fn rule_ids_are_lowercase_letters_digits_and_hyphens_and_unique() {
    let body = "description: d\n    enforcement: required\n    never: {select: {from: {kind: a}}, reach: direct}";
    expect(
        &file(&format!(
            "rules:\n  - id: rule-2\n    {body}\n  - id: rule-2\n    {body}\n  - id: Rule\n    {body}\n  - id: rule_3\n    {body}\n"
        )),
        &[
            ("/rules/1/id", "Rule `rule-2` is defined twice"),
            ("/rules/2/id", "A rule's id is lowercase letters, digits and hyphens"),
            ("/rules/3/id", "A rule's id is lowercase letters, digits and hyphens"),
        ],
    );
}

#[test]
fn a_rule_has_exactly_one_body() {
    let message = "A rule has exactly one body: one of never, only, values, must, no-cycles, same-value";
    expect(
        &file(
            "rules:\n  - {id: none, description: d, enforcement: required}\n  - id: two\n    description: d\n    enforcement: required\n    never: {select: {}, reach: direct}\n    no-cycles: {select: {}}\n",
        ),
        &[("/rules/0", message), ("/rules/1", message)],
    );
}

#[test]
fn text_is_missing_empty_or_not_text() {
    let body = "enforcement: required\n    no-cycles: {select: {}}";
    expect(
        &file(&format!(
            "rules:\n  - id: a\n    {body}\n  - id: b\n    description: ' '\n    {body}\n  - id: c\n    description: 3\n    {body}\n"
        )),
        &[
            ("/rules/0/description", "Missing a description"),
            ("/rules/1/description", "a description may not be empty"),
            ("/rules/2/description", "Expected a description as a string"),
        ],
    );
}

#[test]
fn entity_selector_fields_take_strings_globs_and_scalars() {
    expect(
        &file(
            r#"selectors:
  entities:
    a: {description: A., kind: [package, 3]}
    b: {description: B., kind: []}
    c: {description: C., name: 'x***'}
    d: {description: D., path: [ok, 'y***']}
    e: {description: E., data: 3}
    f: {description: F., data: {tier: [gold], size: 'z***', count: 2, flag: true, label: 'gold*'}}
    g: {description: G., in: missing}
    h: {description: H., in: 3}
    i: {description: I., where: 3}
    j: {description: J., kind: x}
    k: {description: K., colour: red}
rules: []
"#,
        ),
        &[
            ("/selectors/entities/a/kind/1", "Expected a string"),
            ("/selectors/entities/b/kind", "Expected a string or a non-empty list of strings"),
            (
                "/selectors/entities/c/name",
                "`x***` has 3 `*` in a row; a glob has `*` and `**` only",
            ),
            (
                "/selectors/entities/d/path/1",
                "`y***` has 3 `*` in a row; a glob has `*` and `**` only",
            ),
            ("/selectors/entities/e/data", "Expected a mapping of `data` fields"),
            ("/selectors/entities/f/data/tier", "Expected a string glob, a number or a Boolean"),
            (
                "/selectors/entities/f/data/size",
                "`z***` has 3 `*` in a row; a glob has `*` and `**` only",
            ),
            (
                "/selectors/entities/g/in",
                "Unknown entity selector `missing`; the file declares `a`, `b`, `c`, `d`, `e`, `f`, `g`, `h`, `i`, `j`, `k`",
            ),
            ("/selectors/entities/h/in", "Expected a selector's name"),
            ("/selectors/entities/i/where", "Expected a CEL expression"),
            (
                "/selectors/entities/k/colour",
                "Unknown field `colour`; expected one of kind, name, path, id, data, in, not, where",
            ),
        ],
    );
}

#[test]
fn an_expression_that_does_not_parse_says_so() {
    let found = problems(&file(
        "selectors:\n  entities:\n    a: {description: A., where: 'item.'}\nrules: []\n",
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "/selectors/entities/a/where");
    assert!(found[0].1.starts_with("The expression doesn't parse: "), "{found:?}");
}

#[test]
fn relationship_selector_fields_are_checked() {
    expect(
        &file(
            r#"selectors:
  relationships:
    r: {description: R., in: missing}
    s: {description: S., in: 3}
    t: {description: T., data: {k: [1]}}
    u: {description: U., not: nope}
    v: {description: V., where: 'other'}
    w: {description: W., name: x}
    x: {description: X., kind: calls, in: r, not: {kind: loads}, data: {secure: true}, where: 'from.id != to.id && item.kind == "calls"'}
rules: []
"#,
        ),
        &[
            (
                "/selectors/relationships/r/in",
                "Unknown relationship selector `missing`; the file declares `r`, `s`, `t`, `u`, `v`, `w`, `x`",
            ),
            ("/selectors/relationships/s/in", "Expected a selector's name"),
            ("/selectors/relationships/t/data/k", "Expected a string glob, a number or a Boolean"),
            (
                "/selectors/relationships/u/not",
                "Unknown relationship selector `nope`; the file declares `r`, `s`, `t`, `u`, `v`, `w`, `x`",
            ),
            (
                "/selectors/relationships/v/where",
                "Unknown variable `other`; this expression can see `item`, `from`, `to`",
            ),
            (
                "/selectors/relationships/w/name",
                "Unknown field `name`; expected one of kind, data, in, not, where",
            ),
        ],
    );
}

#[test]
fn a_selector_may_not_include_or_exclude_itself() {
    let message = |name: &str| format!("Selector `{name}` refers to itself through `in` or `not`");
    let (a, b, c, q, r, s, t, x) = (
        message("a"),
        message("b"),
        message("c"),
        message("q"),
        message("r"),
        message("s"),
        message("t"),
        message("x"),
    );
    expect(
        &file(
            r#"selectors:
  entities:
    a: {description: A., in: b, not: b}
    b: {description: B., in: a, not: a}
    c: {description: C., not: {not: c}}
    p: {description: P., in: q}
    q: {description: Q., in: r}
    r: {description: R., in: q}
    k: {description: K., kind: k}
    l: {description: L., in: k}
    m: {description: M., in: l, not: k}
  relationships:
    s: {description: S., not: t}
    t: {description: T., in: s}
    x: {description: X., not: {in: x}}
    y: {description: Y., kind: y}
    z: {description: Z., in: y, not: {in: y}}
rules: []
"#,
        ),
        &[
            ("/selectors/entities/a", &a),
            ("/selectors/entities/b", &b),
            ("/selectors/entities/c", &c),
            ("/selectors/entities/q", &q),
            ("/selectors/entities/r", &r),
            ("/selectors/relationships/s", &s),
            ("/selectors/relationships/t", &t),
            ("/selectors/relationships/x", &x),
        ],
    );
}

#[test]
fn a_reference_to_an_undeclared_selector_lists_the_declared_ones() {
    expect(
        &rule("never: {select: {from: missing, via: absent, over: x}, reach: direct}"),
        &[
            (
                "/rules/0/never/select/from",
                "Unknown entity selector `missing`; the file declares none",
            ),
            (
                "/rules/0/never/select/via",
                "Unknown relationship selector `absent`; the file declares none",
            ),
            ("/rules/0/never/select/over", "Unknown field `over`; expected one of from, to, via"),
        ],
    );
}

#[test]
fn each_body_names_what_it_needs() {
    expect(&rule("never: {reach: direct}"), &[("/rules/0/never", "`never` needs `select`")]);
    expect(
        &rule("never: {select: {}, reach: sideways}"),
        &[("/rules/0/never/reach", "Expected `reach: direct` or `reach: transitive`")],
    );
    expect(
        &rule("only: {scope: {}, allow: []}"),
        &[("/rules/0/only/allow", "Expected a non-empty list of allowed forms")],
    );
    expect(
        &rule("only: {scope: {}, allow: [3, {}]}"),
        &[
            ("/rules/0/only/allow/0", "Expected a mapping"),
            ("/rules/0/only/allow/1", "An allowed form gives `to`, `via` or both"),
        ],
    );
    expect(&rule("only: {scope: {}}"), &[("/rules/0/only", "`only` needs `allow`")]);
    let both = "`values` takes exactly one of `none-of` and `subset-of`";
    expect(
        &rule("values: {select: {kind: a}, field: data.tags, none-of: [x], subset-of: [y]}"),
        &[("/rules/0/values", both)],
    );
    expect(&rule("values: {select: {kind: a}, field: data.tags}"), &[("/rules/0/values", both)]);
    expect(
        &rule("values: {select: {kind: a}, field: data.tags, none-of: []}"),
        &[("/rules/0/values/none-of", "Expected a non-empty list of values")],
    );
    expect(
        &rule("values: {select: {kind: a}, field: data.tags, subset-of: [[1], {}, x, 1, true]}"),
        &[
            ("/rules/0/values/subset-of/0", "Expected a string, number or Boolean"),
            ("/rules/0/values/subset-of/1", "Expected a string, number or Boolean"),
        ],
    );
    loads(&rule("values: {select: {kind: a}, field: data.tags, subset-of: [x, 1, true]}"));
    expect(
        &rule("must: {select: {kind: a}, message: \"'m'\"}"),
        &[("/rules/0/must", "`must` needs `expression`")],
    );
}

#[test]
fn a_field_path_is_id_kind_or_a_data_field() {
    expect(
        &rule("same-value: {select: {kind: a}, field: name}"),
        &[(
            "/rules/0/same-value/field",
            "`name` is no field path: write `id`, `kind` or `data.<field>`",
        )],
    );
    expect(
        &rule("same-value: {select: {kind: a}, field: 'data..x'}"),
        &[("/rules/0/same-value/field", "`data..x` has an empty step")],
    );
    expect(
        &rule("same-value: {select: {kind: a}, field: 'data.'}"),
        &[("/rules/0/same-value/field", "`data.` has an empty step")],
    );
    for field in ["id", "kind", "data.a", "data.a.b"] {
        loads(&rule(&format!("same-value: {{select: {{kind: a}}, field: {field}}}")));
    }
}

#[test]
fn expressions_see_only_their_places_variables() {
    loads(&rule(
        "must: {select: {from: {kind: a}}, expression: 'from.kind == to.kind && item.kind == \"x\"', message: \"from.id + to.id + item.id\"}",
    ));
    expect(
        &rule("must: {select: {kind: a}, expression: 'from.kind == \"a\"', message: \"item.id\"}"),
        &[(
            "/rules/0/must/expression",
            "Unknown variable `from`; this expression can see `item`",
        )],
    );
    expect(
        &rule("values: {select: {kind: a}, field: data.tags, none-of: [x], message: 'item.id + to.id'}"),
        &[(
            "/rules/0/values/message",
            "Unknown variable `to`; this expression can see `violation`, `item`",
        )],
    );
    loads(&rule(
        "never: {select: {}, reach: direct, message: 'violation.from + from.id + to.id'}",
    ));
}

#[test]
fn expressions_call_only_known_functions() {
    let must = |expression: &str| {
        rule(&format!(
            "must: {{select: {{kind: a}}, expression: '{expression}', message: \"'m'\"}}"
        ))
    };
    let at = "/rules/0/must/expression";
    expect(&must("nope(item)"), &[(at, "Unknown function `nope`")]);
    expect(&must("math.nope(1) == 1"), &[(at, "Unknown function `math.nope`")]);
    expect(&must("geo.greatest(1, 2) == 2"), &[(at, "Unknown function `geo.greatest`")]);
    loads(&must("math.greatest(1, 2) == 2 && item.id.size() > 0"));
    // `matches` is standard CEL, but the interpreter is built without regular expressions: a call to it, as a method or
    // a function, fails when the file loads rather than when the rule runs.
    let matches = "`matches()` is not available: rules have no regular expressions; test text with `startsWith`, \
                   `endsWith`, `contains`, `charAt`, `substring`, `size` or `in` a list";
    expect(&must("item.id.matches(\"^a\")"), &[(at, matches)]);
    expect(&must("matches(item.id, \"^a\")"), &[(at, matches)]);
    expect(
        &must("tables.owners.row(item).hasValue()"),
        &[(at, "Unknown table `owners`; the file declares none")],
    );
    let with_table = |expression: &str| {
        file(&format!(
            "tables:\n  owners: {{description: O., key: data.name, columns: [team], rows: [{{key: a}}]}}\n  teams: {{description: T., key: data.name, columns: [lead], rows: [{{key: a}}]}}\nrules:\n  - id: r\n    description: d\n    enforcement: required\n    must: {{select: {{kind: a}}, expression: '{expression}', message: \"'m'\"}}\n"
        ))
    };
    loads(&with_table("tables.owners.row(item).hasValue()"));
    expect(
        &with_table("tables.missing.row(item).hasValue()"),
        &[(at, "Unknown table `missing`; the file declares `owners`, `teams`")],
    );
    expect(
        &with_table("tables.owners.rows(item).hasValue()"),
        &[(
            at,
            "Unknown function `tables.owners.rows`; a table has one function, `tables.<name>.row(entity)`",
        )],
    );
}

#[test]
fn expressions_are_checked_inside_lists_maps_and_macros() {
    let must = |expression: &str| {
        rule(&format!(
            "must: {{select: {{kind: a}}, expression: '{expression}', message: \"'m'\"}}"
        ))
    };
    let at = "/rules/0/must/expression";
    let other = "Unknown variable `other`; this expression can see `item`";
    expect(&must("[other].size() > 0"), &[(at, other)]);
    expect(&must("{\"k\": other}.size() > 0"), &[(at, other)]);
    expect(&must("{other: 1}.size() > 0"), &[(at, other)]);
    expect(&must("[1].exists(t, t == other)"), &[(at, other)]);
    expect(&must("[other].exists(t, t == 1)"), &[(at, other)]);
    // A macro's variable is bound inside it only.
    loads(&must("[1].all(t, t > 0)"));
    expect(
        &must("[1].exists(t, t > 0) && t > 0"),
        &[(at, "Unknown variable `t`; this expression can see `item`")],
    );
    expect(&must("Point{x: 1} == item"), &[(at, "Message construction is not supported")]);
}

#[test]
fn tables_check_their_shape() {
    let table = |fields: &str| file(&format!("tables:\n  t: {{description: T., key: data.path, {fields}}}\nrules: []\n"));
    expect(
        &table("precedence: last, columns: [c], rows: []"),
        &[("/tables/t/precedence", "Expected `first`")],
    );
    expect(
        &table("columns: [key, a, a, b], rows: []"),
        &[
            ("/tables/t/columns/0", "Column `key` is reserved or repeated"),
            ("/tables/t/columns/2", "Column `a` is reserved or repeated"),
        ],
    );
    expect(&table("columns: [a, 3], rows: []"), &[("/tables/t/columns/1", "Expected a string")]);
    expect(
        &table("columns: a, rows: []"),
        &[("/tables/t/columns", "Expected a list of strings")],
    );
    expect(&table("columns: [a], rows: 3"), &[("/tables/t/rows", "Expected a list of rows")]);
    expect(&table("columns: [a]"), &[("/tables/t", "Missing rows")]);
    expect(
        &table("columns: [a], rows: [3, {a: [x]}, {key: 'p***'}, {key: q, a: 'r***'}]"),
        &[
            ("/tables/t/rows/0", "Expected a mapping"),
            ("/tables/t/rows/1/key", "Missing a row key"),
            ("/tables/t/rows/2/key", "`p***` has 3 `*` in a row; a glob has `*` and `**` only"),
            ("/tables/t/rows/3/a", "`r***` has 3 `*` in a row; a glob has `*` and `**` only"),
        ],
    );
    // Without columns a table only says which entities have a row.
    loads(&table("rows: [{key: 'packages/*'}]"));
    // Rows that end differently never match one value.
    loads(&table("columns: [a], rows: [{key: '*a'}, {key: '*b', a: []}]"));
    expect(
        &table("columns: [a], rows: [{key: '*a'}, {key: 'b*'}]"),
        &[(
            "/tables/t/rows/1/key",
            "Row `b*` overlaps the earlier row `*a`; make them disjoint, or declare `precedence: first` so the first matching row applies",
        )],
    );
}

#[test]
fn a_lookup_names_a_declared_table_its_columns_and_what_a_missing_row_means() {
    let only = |to: &str| {
        file(&format!(
            "tables:\n  t: {{description: T., key: data.path, columns: [c, d], rows: []}}\nrules:\n  - id: r\n    description: d\n    enforcement: required\n    only: {{scope: {{}}, allow: [{{to: {to}}}]}}\n"
        ))
    };
    let at = "/rules/0/only/allow/0/to";
    loads(&only("{table: t, columns: [c, d], missing: skip}"));
    expect(
        &only("{table: missing, columns: [c], missing: skip}"),
        &[(&format!("{at}/table"), "Unknown table `missing`; the file declares `t`")],
    );
    expect(
        &only("{table: t, columns: [], missing: skip}"),
        &[(&format!("{at}/columns"), "Expected a non-empty list of the table's columns")],
    );
    expect(
        &only("{table: t, missing: skip}"),
        &[(&format!("{at}/columns"), "Expected a non-empty list of the table's columns")],
    );
    expect(
        &only("{table: t, columns: [c, e], missing: skip}"),
        &[(&format!("{at}/columns/1"), "Table `t` has no column `e`; it has c, d")],
    );
    let missing = "Say what an entity with no row means: `missing: violation` or `missing: skip`";
    expect(
        &only("{table: t, columns: [c], missing: maybe}"),
        &[(&format!("{at}/missing"), missing)],
    );
    expect(&only("{table: t, columns: [c]}"), &[(&format!("{at}/missing"), missing)]);
    expect(
        &only("{table: t, columns: [c], missing: skip, extra: 1}"),
        &[(
            &format!("{at}/extra"),
            "Unknown field `extra`; expected one of table, columns, missing",
        )],
    );
    expect(
        &rule("only: {scope: {}, allow: [{to: {table: t, columns: [c], missing: skip}}]}"),
        &[(&format!("{at}/table"), "Unknown table `t`; the file declares none")],
    );
}

#[test]
fn exceptions_are_a_list_of_mappings_with_a_reason() {
    let never = "never: {select: {}, reach: direct}";
    expect(
        &rule(&format!("{never}\n    exceptions: {{}}")),
        &[("/rules/0/exceptions", "Expected a list of exceptions")],
    );
    expect(
        &rule(&format!("{never}\n    exceptions: [3]")),
        &[("/rules/0/exceptions/0", "Expected a mapping")],
    );
    expect(
        &rule(&format!(
            "{never}\n    exceptions:\n      - {{from: a, to: b, reason: R., max: 0}}\n      - {{from: a, to: c, reason: R., max: -1}}\n      - {{from: a, to: d, reason: R., max: 1.5}}\n      - {{from: a, to: e, reason: R., max: x}}"
        )),
        &[
            ("/rules/0/exceptions/0/max", "Expected a positive whole number"),
            ("/rules/0/exceptions/1/max", "Expected a positive whole number"),
            ("/rules/0/exceptions/2/max", "Expected a positive whole number"),
            ("/rules/0/exceptions/3/max", "Expected a positive whole number"),
        ],
    );
}

#[test]
fn a_relational_entry_names_one_violation_or_a_budget() {
    expect(
        &rule(
            "never: {select: {}, reach: direct}\n    exceptions:\n      - {from: a, to: b, max: 2, reason: R.}\n      - {from: b, reason: R.}\n      - {from: c, max: 1, reason: R.}\n      - {to: d, reason: R.}",
        ),
        &[
            (
                "/rules/0/exceptions/0",
                "An entry gives `to` (one violation) or `max` (a budget), not both",
            ),
            ("/rules/0/exceptions/1", "Name the violation's `to`, or give a budget with `max`"),
            ("/rules/0/exceptions/3/from", "Missing `from`"),
        ],
    );
    // An `only` entry with just `from` names the source's missing row.
    loads(&rule(
        "only: {scope: {}, allow: [{via: {kind: x}}]}\n    exceptions:\n      - {from: b, reason: R.}",
    ));
}

#[test]
fn a_values_entry_names_the_rules_field_and_one_value_or_a_budget() {
    let values = "values: {select: {kind: a}, field: data.tags, none-of: [x]}\n    exceptions:";
    expect(
        &rule(&format!(
            "{values}\n      - {{entity: a, field: data.other, value: x, reason: R.}}\n      - {{entity: b, value: x, reason: R.}}\n      - {{entity: c, field: data.tags, value: x, max: 2, reason: R.}}\n      - {{entity: d, field: data.tags, reason: R.}}\n      - {{entity: e, field: data.tags, value: x, reason: R.}}"
        )),
        &[
            ("/rules/0/exceptions/0/field", "Expected the rule's field path, `data.tags`"),
            ("/rules/0/exceptions/1", "Missing `field`, the rule's field path"),
            (
                "/rules/0/exceptions/2",
                "An entry gives `value` (one violation) or `max` (a budget), not both",
            ),
            ("/rules/0/exceptions/3", "Name the offending `value`, or give a budget with `max`"),
        ],
    );
    expect(
        &rule(&format!(
            "{values}\n      - {{entity: a, field: data.tags, max: 2, reason: R.}}\n      - {{entity: a, field: data.tags, value: x, reason: R.}}\n      - {{entity: b, field: data.tags, value: x, reason: R.}}"
        )),
        &[(
            "/rules/0/exceptions/1",
            "This entry and /rules/0/exceptions/0 both cover the same violations; for one rule and entity, entries are either exact or a single budget",
        )],
    );
}

#[test]
fn must_same_value_and_no_cycles_entries_have_their_own_keys() {
    let must = "must: {select: {kind: a}, expression: 'true', message: \"'m'\"}\n    exceptions:";
    loads(&rule(&format!("{must}\n      - {{entity: a, reason: R.}}")));
    expect(
        &rule(&format!("{must}\n      - {{from: a, reason: R.}}")),
        &[
            ("/rules/0/exceptions/0/entity", "Missing `entity`"),
            ("/rules/0/exceptions/0/from", "Unknown field `from`; expected one of entity, reason"),
        ],
    );
    // A `must` over relationships is keyed by its ends.
    loads(&rule(
        "must: {select: {via: {kind: x}}, expression: 'true', message: \"'m'\"}\n    exceptions:\n      - {from: a, to: b, reason: R.}",
    ));
    let same = "same-value: {select: {kind: a}, field: data.version}\n    exceptions:";
    loads(&rule(&format!(
        "{same}\n      - {{field: data.version, value: ['2', '1'], reason: R.}}"
    )));
    let sorted = "Expected the sorted list of distinct values the rule found";
    expect(
        &rule(&format!(
            "{same}\n      - {{field: data.version, value: [], reason: R.}}\n      - {{field: data.version, value: '1', reason: R.}}"
        )),
        &[("/rules/0/exceptions/0/value", sorted), ("/rules/0/exceptions/1/value", sorted)],
    );
    let cycles = "no-cycles: {select: {}}\n    exceptions:";
    loads(&rule(&format!("{cycles}\n      - {{members: [b, a], reason: R.}}")));
    let members = "Expected the sorted IDs of the component's members";
    expect(
        &rule(&format!(
            "{cycles}\n      - {{members: [], reason: R.}}\n      - {{members: [a, 1], reason: R.}}\n      - {{members: a, reason: R.}}"
        )),
        &[
            ("/rules/0/exceptions/0/members", members),
            ("/rules/0/exceptions/1/members", members),
            ("/rules/0/exceptions/2/members", members),
        ],
    );
    // A component has no `from` or entity for a budget to clash on.
    expect(
        &rule(&format!(
            "{cycles}\n      - {{members: [a, b], max: 2, reason: R.}}\n      - {{members: [a, b], reason: R.}}"
        )),
        &[("/rules/0/exceptions/0/max", "Unknown field `max`; expected one of members, reason")],
    );
    expect(
        &rule(&format!(
            "{cycles}\n      - {{members: [b, a], reason: R.}}\n      - {{members: [a, b], reason: Again.}}"
        )),
        &[(
            "/rules/0/exceptions/1",
            "This entry and /rules/0/exceptions/0 both cover the same violations; for one rule and entity, entries are either exact or a single budget",
        )],
    );
}

#[test]
fn namespaces_are_not_values_and_a_has_test_names_no_namespace() {
    let must = |expression: &str| {
        rule(&format!(
            "must: {{select: {{kind: a}}, expression: '{expression}', message: \"'m'\"}}"
        ))
    };
    let at = "/rules/0/must/expression";
    expect(&must("prose == 1"), &[(at, "`prose` is a namespace of functions, not a value")]);
    expect(&must("tables == 1"), &[(at, "`tables` is a namespace of functions, not a value")]);
    // `has(nope.x)` is a test of a variable's field, not a function `nope.x.size`.
    expect(
        &must("has(nope.x).size() > 0"),
        &[(at, "Unknown variable `nope`; this expression can see `item`")],
    );
}

#[test]
fn no_cycles_takes_only_a_selection_and_a_message() {
    expect(
        &rule("no-cycles: {select: {}, field: data.x}"),
        &[("/rules/0/no-cycles/field", "Unknown field `field`; expected one of select, message")],
    );
}

#[test]
fn rows_naming_private_use_characters_are_still_told_apart() {
    // `\u{e000}*` matches `\u{e000}x`, which `*\u{e000}` doesn't: the earlier row doesn't cover the later.
    loads(&file(
        "tables:\n  t: {description: T., key: data.path, precedence: first, rows: [{key: \"*\\ue000\"}, {key: \"\\ue000*\"}]}\nrules: []\n",
    ));
}
