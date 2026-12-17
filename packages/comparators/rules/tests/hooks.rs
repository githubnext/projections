//! Hooks (`projections_comparator_rules::hooks`): single expressions an extractor checks when a definition loads and
//! evaluates per item, natively, under the cost meter.

use projections_comparator_rules::hooks::{DEFAULT_BUDGET, EVALUATION, Environment, INVALID, Meter, Scope, Ty};
use projections_comparator_rules::types::{list, map};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn record(fields: &[(&str, Ty)]) -> Ty {
    Ty::Record(
        fields
            .iter()
            .map(|(name, ty)| ((*name).to_owned(), ty.clone()))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn model() -> Ty {
    record(&[
        ("name", Ty::String),
        ("dbName", Ty::String),
        ("docs", list(Ty::String)),
        ("tags", map(Ty::String, Ty::String)),
    ])
}

fn field() -> Ty {
    record(&[
        ("name", Ty::String),
        ("dbName", Ty::String),
        ("optional", Ty::Bool),
        ("docs", list(Ty::String)),
        ("tags", map(Ty::String, Ty::String)),
    ])
}

/// What a table's hook sees, and what a column's sees.
fn scopes() -> Vec<(&'static str, Scope)> {
    vec![
        ("table", Scope::default().with("model", model())),
        ("column", Scope::default().with("model", model()).with("field", field())),
    ]
}

fn column() -> (Value, Value) {
    (
        json!({"name": "Customer", "dbName": "customers", "docs": ["@audited"], "tags": {"audited": ""}}),
        json!({"name": "sessionToken", "dbName": "session_token", "optional": true, "docs": ["@retention 30"], "tags": {"retention": "30"}}),
    )
}

fn evaluate(source: &str) -> Result<Value, String> {
    let hook = Environment::new()
        .compile(source, "/inputs/conventions/fields/retention/value", &scopes()[1..], &Ty::Dyn)
        .map_err(|failure| failure[0].message.clone())?;
    let (model, field) = column();
    hook.evaluate(&[("model", &model), ("field", &field)], &Meter::new(DEFAULT_BUDGET))
        .map_err(|failure| failure[0].message.clone())
}

fn problems(source: &str, returns: &Ty) -> Vec<String> {
    match Environment::new().compile(source, "/hook", &scopes(), returns) {
        Ok(_) => vec![],
        Err(failure) => {
            assert!(
                failure
                    .iter()
                    .all(|diagnostic| diagnostic.code == INVALID && diagnostic.path == "/hook")
            );
            failure.into_iter().map(|diagnostic| diagnostic.message).collect()
        }
    }
}

#[test]
fn a_hook_reads_the_item_it_runs_on() {
    assert_eq!(
        evaluate("has(field.tags.retention) ? int(field.tags.retention) : null"),
        Ok(json!(30))
    );
    assert_eq!(evaluate("has(field.tags.pii) ? true : null"), Ok(Value::Null));
    assert_eq!(evaluate("model.dbName + '.' + field.dbName"), Ok(json!("customers.session_token")));
    assert_eq!(
        evaluate("{'column': field.dbName, 'tags': field.tags}"),
        Ok(json!({"column": "session_token", "tags": {"retention": "30"}}))
    );
}

#[test]
fn a_hook_that_names_what_it_cant_see_fails_to_load_naming_it() {
    // A table's hook has no `field`; a column's has no field `nmae`.
    let both = problems("field.nmae == 'id'", &Ty::Dyn);
    assert!(
        both.iter()
            .any(|message| message.starts_with("For table: ") && message.contains("`field`")),
        "{both:?}"
    );
    assert!(
        both.iter()
            .any(|message| message.starts_with("For column: ") && message.contains("`nmae`")),
        "{both:?}"
    );
    // A problem every kind has is said once, without naming them.
    let everywhere = problems("model.owner", &Ty::Dyn);
    assert_eq!(everywhere.len(), 1, "{everywhere:?}");
    assert!(
        everywhere[0].contains("`owner`") && !everywhere[0].starts_with("For "),
        "{everywhere:?}"
    );
    assert!(problems("readFile('secrets.txt')", &Ty::Dyn)[0].contains("Undeclared function `readFile`"));
    assert!(problems("model.name +", &Ty::Dyn)[0].contains("Invalid CEL"));
}

#[test]
fn a_hook_of_the_wrong_type_fails_to_load() {
    assert_eq!(problems("model.name", &Ty::String), Vec::<String>::new());
    assert_eq!(
        problems("model.name.endsWith('s') ? model.name : null", &Ty::String),
        Vec::<String>::new()
    );
    assert!(problems("size(model.docs)", &Ty::String)[0].contains("returns int, not string or null"));
    assert!(problems("model.docs.size() + 'x'", &Ty::Dyn)[0].contains("No overload for `+`"));
    assert!(problems("bytes(model.name)", &Ty::Dyn)[0].contains("JSON form"));
    assert!(problems("optional.of(model.name)", &Ty::Dyn)[0].contains("JSON form"));
}

#[test]
fn a_hook_that_fails_when_it_runs_names_itself() {
    let failure = Environment::new()
        .compile("int(model.name)", "/hook", &scopes()[..1], &Ty::Dyn)
        .unwrap()
        .evaluate(&[("model", &column().0)], &Meter::new(DEFAULT_BUDGET))
        .unwrap_err();
    assert_eq!(failure[0].code, EVALUATION);
    assert!(failure[0].message.contains("int(model.name)"), "{}", failure[0].message);
}

#[test]
fn every_hook_runs_under_its_cost_budget() {
    let hook = Environment::new()
        .compile(
            "lists.range(1000).map(i, lists.range(1000).map(j, i * j))",
            "/hook",
            &scopes()[..1],
            &Ty::Dyn,
        )
        .unwrap();
    let model = column().0;
    let meter = Meter::new(10_000);
    let failure = hook.evaluate(&[("model", &model)], &meter).unwrap_err();
    assert_eq!(failure[0].code, EVALUATION);
    assert!(failure[0].message.contains("cost budget"), "{}", failure[0].message);
    // A meter is shared across an extraction's hooks: past its budget, every hook fails.
    let cheap = Environment::new().compile("model.name", "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    assert!(cheap.evaluate(&[("model", &model)], &meter).is_err());
    assert_eq!(
        cheap.evaluate(&[("model", &model)], &Meter::new(DEFAULT_BUDGET)),
        Ok(json!("Customer"))
    );
}

#[test]
fn an_extractor_declares_helpers_its_hooks_call_and_check() {
    let environment = Environment::new().helper("tableId", vec![Ty::String], Ty::String, |args| {
        Ok(json!(format!("table:{}", args[0].as_str().unwrap_or_default())))
    });
    let hook = environment
        .compile("tableId(model.dbName)", "/hook", &scopes()[..1], &Ty::String)
        .unwrap();
    assert_eq!(
        hook.evaluate(&[("model", &column().0)], &Meter::new(DEFAULT_BUDGET)),
        Ok(json!("table:customers"))
    );
    let wrong = environment.compile("tableId(size(model.docs))", "/hook", &scopes()[..1], &Ty::Dyn);
    assert!(
        wrong.err().unwrap()[0]
            .message
            .contains("Argument 1 of `tableId` is int, not string")
    );
}

/// A hook can call CEL's functions, the standard library's pure functions and its extractor's helpers, and nothing
/// else: none of them reads a file, runs a program, reads the environment or reaches the network, so a hook can't.
#[test]
fn a_hook_can_reach_nothing_beyond_its_values() {
    for call in [
        "readFile('/etc/passwd')",
        "files.read('a')",
        "env('HOME')",
        "getenv('HOME')",
        "exec('ls')",
        "http.get('https://example.com')",
        "fetch('https://example.com')",
        "now()",
        "graph.entity('a')",
        "generated.only(model)",
        "entity('a')",
        "tokens('a')",
    ] {
        let found = problems(call, &Ty::Dyn);
        assert!(
            found
                .iter()
                .any(|message| message.contains("Undeclared") || message.contains("reads a comparison")),
            "{call}: {found:?}"
        );
    }
    // The library functions that read a comparison aren't registered for hooks, so a hook that calls one fails to load.
    for function in projections_comparator_rules::library::LIBRARY
        .iter()
        .filter(|function| function.run.is_none())
    {
        let found = problems(&format!("{}(model.name)", function.name), &Ty::Dyn);
        assert!(
            found.iter().any(|message| message.contains("reads a comparison")),
            "{}: {found:?}",
            function.name
        );
    }
}
