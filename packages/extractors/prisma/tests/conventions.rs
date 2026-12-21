//! The built-in's conventions fail to load, naming the problem, and need no trust.

use projections_extractor_prisma::conventions::{check, hook};
use projections_extractor_prisma::{Options, defaults, extract};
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
    assert!(has(&found, "/inputs/conventions/fields/both", "not both"), "{found:?}");
    assert!(has(&found, "/inputs/conventions/fields/neither", "needs a source"), "{found:?}");
    assert!(
        has(&found, "/inputs/conventions/fields/extra/when", "Unknown field `when`"),
        "{found:?}"
    );
    assert!(has(&found, "/inputs/conventions/fields/nowhere/on", "nonempty list"), "{found:?}");
}

#[test]
fn an_ill_typed_hook_fails_to_load_naming_it() {
    let at = "/inputs/conventions/fields/x/value";
    let hook_problems = |on: Value, source: &str| problems(json!({"fields": {"x": {"on": on, "value": source}}}));
    assert!(has(&hook_problems(json!(["column"]), "field.nmae"), at, "`nmae`"));
    // A table's hook has no `field`, so a hook on tables and columns that reads it fails for tables.
    let found = hook_problems(json!(["table", "column"]), "field.name");
    assert!(has(&found, at, "For table: ") && found.len() == 1, "{found:?}");
    assert!(has(&hook_problems(json!(["enum"]), "enum.values + 1"), at, "No overload for `+`"));
    assert!(has(&hook_problems(json!(["table"]), "bytes(model.name)"), at, "JSON form"));
    assert!(has(&hook_problems(json!(["table"]), "model.name +"), at, "Invalid CEL"));
    assert!(has(
        &hook_problems(json!(["table"]), "readFile('.env')"),
        at,
        "Undeclared function `readFile`"
    ));
    assert!(hook("x", &["column"], "field.nmae").is_err());
    assert!(hook("x", &["enum"], "enum.values.exists(value, value == 'ADMIN')").is_ok());
}

#[test]
fn a_hook_that_fails_when_it_runs_fails_the_extraction_naming_the_item() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("schema.prisma"),
        "datasource db {\n  provider = \"sqlite\"\n  url = \"file:dev.db\"\n}\n\nmodel Customer {\n  id Int @id\n  /// @retention a month\n  phone String\n}\n",
    )
    .unwrap();
    let hook = "has(field.tags.retention) ? int(field.tags.retention) : null";
    let definition = json!({"id": "database", "extractor": "prisma-schema",
        "inputs": {"conventions": {"fields": {"retentionDays": {"on": ["column"], "value": hook}}}}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let failed = Failed::summarized(&testing::extract(&cx, |cx| extract(cx, defaults)).unwrap_err(), Summaries::Sdk);
    // Its summary is the built-in's own words; the hook's failure is the first error, at the item's declaration.
    assert_eq!(
        failed.summary,
        "A convention failed on an item it draws on: fix its hook, as the first error says"
    );
    let first = failed.first.unwrap();
    assert_eq!((first.path.as_deref(), first.line), (Some("schema.prisma"), Some(9)));
    assert!(
        first.message.starts_with("/inputs/conventions/fields/retentionDays/value: "),
        "{first}"
    );
    assert!(first.message.ends_with("(on column `Customer.phone`)"), "{first}");
}

#[test]
fn an_extractions_hooks_share_one_budget_whether_declared_or_composed() {
    use projections_extractor_prisma::{Database, STAGE_ENTITIES, Stage, conventions::Meter};
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("schema.prisma"),
        "model Customer {\n  id Int @id\n  name String\n}\n",
    )
    .unwrap();
    let cx = || {
        let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
        testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap())
    };
    // A stage before the conventions spends the budget: every hook after it fails, the exported stage's too.
    let spend = Stage::new("spend", |database: &mut Database| {
        database.budget = Meter::new(0);
        Ok(())
    });
    let composed = defaults(&Options::default()).after(
        STAGE_ENTITIES,
        [spend, hook("upper", &["table"], "model.name.upperAscii()").unwrap()],
    );
    let error = format!("{:#}", testing::extract(&cx(), |cx| extract(cx, |_| composed)).unwrap_err());
    assert!(error.contains("cost budget"), "{error}");
}
