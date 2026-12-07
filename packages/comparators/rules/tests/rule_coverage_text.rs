//! Rule coverage reports: a condition's text as written, where strings hold
//! quotes, escapes and brackets, and the line a `coverage-ignore:` comment of
//! its own excludes.

mod common;

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

/// The coverage of one comparison of empty extractions under `values`, each
/// written as a JSON string in the rules file.
fn covered(head: &str, values: &[(&str, &str)]) -> Value {
    let mut text = format!("format: projections.comparator\nversion: 0\ndefaults:\n  point: false\n  s: ''\nmetadata:\n  values:\n{head}");
    for (name, expression) in values {
        text.push_str(&format!("    {name}: {}\n", serde_json::to_string(expression).unwrap()));
    }
    let comparator = Comparator::with_coverage(&text).unwrap_or_else(|failure| panic!("{failure:?}"));
    let empty = json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": []});
    comparator.compare(&empty, &empty, &json!({})).unwrap();
    comparator.coverage().unwrap()
}

/// Each branch as `(path, line, column, condition, excluded)`, the true outcome only.
fn branches(coverage: &Value) -> Vec<(String, u64, u64, String, Value)> {
    coverage["branches"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["outcome"] == true)
        .map(|entry| {
            (
                entry["path"].as_str().unwrap().to_owned(),
                entry["line"].as_u64().unwrap(),
                entry["column"].as_u64().unwrap(),
                entry["condition"].as_str().unwrap().to_owned(),
                entry.get("excluded").cloned().unwrap_or(Value::Null),
            )
        })
        .collect()
}

#[test]
fn a_condition_ends_where_its_strings_and_calls_do() {
    common::with_stack(|| {
        let coverage = covered(
            "",
            &[
                ("a", r"options.s == 'it\'s' ? 1 : 2"),
                ("b", "options.s == '(' ? 1 : 2"),
                ("c", "options.s == \"[\" ? 1 : 2"),
                ("d", "has(options.point) ? 1 : 2"),
            ],
        );
        let path = |name: &str| format!("/metadata/values/{name}");
        assert_eq!(
            branches(&coverage),
            [
                (path("a"), 8, 9, r"options.s == 'it\'s'".to_owned(), Value::Null),
                (path("b"), 9, 9, "options.s == '('".to_owned(), Value::Null),
                (path("c"), 10, 9, "options.s == \"[\"".to_owned(), Value::Null),
                // `has` is part of its select, and where it starts.
                (path("d"), 11, 9, "has(options.point)".to_owned(), Value::Null),
            ]
        );
    });
}

#[test]
fn a_coverage_ignore_comment_of_its_own_excludes_the_next_line() {
    common::with_stack(|| {
        let coverage = covered(
            "    # coverage-ignore: checked by hand\n",
            &[("x", "options.point ? 'a' : 'b'"), ("y", "options.point ? 'a' : 'b'")],
        );
        let found: Vec<(String, u64, Value)> = branches(&coverage)
            .into_iter()
            .map(|(path, line, _, _, excluded)| (path, line, excluded))
            .collect();
        assert_eq!(
            found,
            [
                ("/metadata/values/x".to_owned(), 9, json!("checked by hand")),
                ("/metadata/values/y".to_owned(), 10, Value::Null),
            ]
        );
    });
}
