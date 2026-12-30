//! The built-in's conventions fail to load, naming the problem, and need no trust.

use projections_extractor_prisma::conventions::check;
use projections_extractor_prisma::{defaults, extract};
use projections_extractor_sdk::{Failed, Summaries, repository_files, testing};
use serde_json::{Value, json};
use std::fs;

/// Every problem `conventions` has, as `pointer: message`.
fn problems(conventions: Value) -> Vec<String> {
    match check(&json!({"conventions": conventions})) {
        Ok(()) => vec![],
        Err(problems) => problems.0.iter().map(|p| format!("{}: {}", p.pointer, p.message)).collect(),
    }
}

fn has(found: &[String], pointer: &str, text: &str) -> bool {
    found
        .iter()
        .any(|problem| problem.starts_with(&format!("{pointer}: ")) && problem.contains(text))
}

#[test]
fn a_definition_with_an_unknown_convention_fails_to_load_naming_it() {
    let found = problems(json!({"columns": {}, "naming": {"tables": {"prefix": "shop_"}}}));
    assert!(
        has(
            &found,
            "/inputs/conventions/columns",
            "`prisma-schema` has no `columns` convention; its conventions are `fields`"
        ),
        "{found:?}"
    );
    assert!(has(&found, "/inputs/conventions/naming", "applies no naming strategy"), "{found:?}");
    assert!(has(&problems(json!(["fields"])), "/inputs/conventions", "Expected an object"));
}

#[test]
fn a_field_that_isnt_one_fails_to_load_naming_it() {
    let found = problems(json!({"fields": {
        "pii": {"on": ["column"], "tag": "@pii"},
        "type": {"on": ["column"], "tag": "type"},
        "owner": {"on": ["tables"], "tag": "owner"},
        "both": {"on": ["table"], "tag": "x", "value": "true"},
        "neither": {"on": ["table"]},
        "extra": {"on": ["table"], "tag": "x", "when": "true"},
        "nowhere": {"on": [], "tag": "x"},
    }}));
    assert!(
        has(&found, "/inputs/conventions/fields/pii/tag", "Write the tag without its `@`: `pii`"),
        "{found:?}"
    );
    assert!(
        has(&found, "/inputs/conventions/fields/type/on/0", "already has data `type`"),
        "{found:?}"
    );
    assert!(
        has(
            &found,
            "/inputs/conventions/fields/owner/on/0",
            "No data fields are drawn on `tables`"
        ),
        "{found:?}"
    );
    assert!(has(&found, "/inputs/conventions/fields/both/value", "use a stage"), "{found:?}");
    assert!(has(&found, "/inputs/conventions/fields/neither", "needs `tag`"), "{found:?}");
    assert!(
        has(&found, "/inputs/conventions/fields/extra/when", "Unknown field `when`"),
        "{found:?}"
    );
    assert!(has(&found, "/inputs/conventions/fields/nowhere/on", "nonempty list"), "{found:?}");
}

#[test]
fn a_cel_hook_fails_the_extraction_pointing_at_a_stage() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("schema.prisma"),
        "model Customer {\n  id Int @id\n  /// @retention 30\n  phone String\n}\n",
    )
    .unwrap();
    let hook = "has(field.tags.retention) ? int(field.tags.retention) : null";
    let definition = json!({"id": "database", "extractor": "prisma-schema",
        "inputs": {"conventions": {"fields": {"retentionDays": {"on": ["column"], "value": hook}}}}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let failed = Failed::summarized(&testing::extract(&cx, |cx| extract(cx, defaults)).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "inputs.conventions isn't valid: fix the convention the first error names"
    );
    let first = failed.first.unwrap();
    assert!(
        first.message.starts_with("/inputs/conventions/fields/retentionDays/value: ") && first.message.contains("use a stage"),
        "{first}"
    );
    // The tag it read is still a convention: the same field as data.
    let definition = json!({"id": "database", "extractor": "prisma-schema",
        "inputs": {"conventions": {"fields": {"retentionDays": {"on": ["column"], "tag": "retention"}}}}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, defaults)).unwrap();
    let text = extraction.to_string();
    assert!(text.contains(r#""retentionDays":"30""#), "{text}");
}
