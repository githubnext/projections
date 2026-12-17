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
    // A problem repeated in one kind is still that kind's alone.
    let repeated = problems("field.nmae + field.nmae", &Ty::Dyn);
    assert!(repeated.iter().any(|message| message.starts_with("For column: ")), "{repeated:?}");
    assert!(repeated.iter().any(|message| message.starts_with("For table: ")), "{repeated:?}");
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
    // At any depth, and a map's keys must be strings.
    assert!(problems("[bytes(model.name)]", &Ty::Dyn)[0].contains("its bytes have none"));
    assert!(problems("{'x': optional.of(model.name)}", &Ty::Dyn)[0].contains("JSON form"));
    assert!(problems("{1: 'x'}", &Ty::Dyn)[0].contains("its int keys have none"));
    assert_eq!(problems("{'x': [model.name], 'y': {'z': 1}}", &Ty::Dyn), Vec::<String>::new());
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
    assert!(!failure[0].message.contains("cost budget"), "{}", failure[0].message);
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
    assert!(
        failure[0].message.starts_with("The hook exceeded its cost budget"),
        "{}",
        failure[0].message
    );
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

/// An environment that has compiled a hook can still declare helpers; the hook keeps the ones it was compiled with.
#[test]
fn an_environment_declares_helpers_after_it_compiles_a_hook() {
    let model = json!({"name": "Customer", "dbName": "customers", "docs": [], "tags": {}});
    let environment = Environment::new().helper("first", vec![Ty::String], Ty::String, |args| Ok(args[0].clone()));
    let early = environment
        .compile("first(model.name)", "/hook", &scopes()[..1], &Ty::String)
        .unwrap();
    let environment = environment.helper("second", vec![Ty::String], Ty::String, |_| Ok(json!("!")));
    let late = environment
        .compile("first(model.name) + second(model.name)", "/hook", &scopes()[..1], &Ty::String)
        .unwrap();
    let meter = Meter::new(DEFAULT_BUDGET);
    assert_eq!(early.evaluate(&[("model", &model)], &meter), Ok(json!("Customer")));
    assert_eq!(late.evaluate(&[("model", &model)], &meter), Ok(json!("Customer!")));
}

#[test]
fn a_hook_checked_in_no_scope_doesnt_load() {
    let failure = Environment::new().compile("1", "/hook", &[], &Ty::Dyn).err().unwrap();
    assert_eq!((failure[0].code.as_str(), failure[0].path.as_str()), (INVALID, "/hook"));
}

/// The checker trusts the type a helper declares, so a value of another type fails the hook, naming the helper.
#[test]
fn a_helper_returns_the_type_it_declares() {
    let model = json!({"name": "Customer", "dbName": "customers", "docs": [], "tags": {}});
    let returning = |returns: Ty, value: Value| {
        let environment = Environment::new().helper("given", vec![Ty::String], returns, move |_| Ok(value.clone()));
        let hook = environment.compile("given(model.name)", "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
        hook.evaluate(&[("model", &model)], &Meter::new(DEFAULT_BUDGET))
    };
    for (returns, value) in [
        (Ty::Dyn, json!({"any": [1, "a", null]})),
        (Ty::Int, json!(1)),
        (Ty::Double, json!(1.5)),
        (Ty::Null, Value::Null),
        (list(Ty::Int), json!([1, 2])),
        (map(Ty::String, Ty::Bool), json!({"a": true})),
        (record(&[("name", Ty::String)]), json!({"name": "a"})),
        (Ty::Object("Entity"), json!({"id": "a", "data": {}})),
    ] {
        assert_eq!(returning(returns.clone(), value.clone()), Ok(value), "{returns}");
    }
    for (returns, value, found) in [
        (Ty::Int, json!("1"), "a string"),
        (Ty::Int, json!(1.5), "a double"),
        (Ty::String, json!(true), "a bool"),
        (Ty::Double, json!(1), "an int"),
        (Ty::String, Value::Null, "null"),
        (Ty::UInt, json!(1), "an int"),
        (list(Ty::Int), json!([1, "2"]), "a list"),
        (map(Ty::String, Ty::Bool), json!({"a": 1}), "a map"),
        (record(&[("name", Ty::String)]), json!({"name": "a", "more": 1}), "a map"),
        (record(&[("name", Ty::String)]), json!({"other": "a"}), "a map"),
        (Ty::Object("Entity"), json!({"id": 1}), "a map"),
        (Ty::Object("Entity"), json!({"unknown": "a"}), "a map"),
        (Ty::Object("nothing"), json!({}), "a map"),
        (Ty::Bool, json!([true]), "a list"),
    ] {
        let failure = returning(returns.clone(), value).unwrap_err();
        assert_eq!(failure[0].code, EVALUATION);
        let expected = format!("The helper `given` returned {found}, not {returns}");
        assert!(failure[0].message.contains(&expected), "{}", failure[0].message);
    }
    // JSON has no int keys: a hook may count such a map, but a helper can't give one.
    let keyed = Environment::new().helper("given", vec![Ty::String], map(Ty::Int, Ty::Bool), |_| Ok(json!({})));
    let hook = keyed.compile("size(given(model.name))", "/hook", &scopes()[..1], &Ty::Int).unwrap();
    let failure = hook.evaluate(&[("model", &model)], &Meter::new(DEFAULT_BUDGET)).unwrap_err();
    assert!(
        failure[0].message.contains("returned a map, not map<int, bool>"),
        "{}",
        failure[0].message
    );
}

#[test]
fn a_helper_cant_be_named_for_a_macro() {
    for name in ["collect", "match", "cond", "template"] {
        let declared = std::panic::catch_unwind(|| Environment::new().helper(name, vec![Ty::String], Ty::String, |_| Ok(Value::Null)));
        assert!(declared.is_err(), "{name}");
    }
}

/// A hook runs natively, without the sandbox's memory cap, so what it can build is bounded before it is built.
#[test]
fn a_hook_cant_outgrow_its_bounds() {
    // Nested `match`es copy their subject per case, growing exponentially: the hook fails to load.
    let mut source = "model.name".to_owned();
    for _ in 0..12 {
        source = format!("match({source}, {{'a': 'x', 'b': 'y', 'c': 'z', 'd': 'w'}}, 'v')");
    }
    let found = problems(&source, &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("expands to more than")), "{found:?}");
    // One large value named many times: converting the result is charged, and fails the budget, not the process.
    let large = json!({"name": "x".repeat(10_000), "dbName": "", "docs": [], "tags": {}});
    let many = format!("[{}]", vec!["model"; 500].join(", "));
    let hook = Environment::new().compile(&many, "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    let failure = hook.evaluate(&[("model", &large)], &Meter::new(1_000_000)).unwrap_err();
    assert!(
        failure[0].message.starts_with("The hook exceeded its cost budget"),
        "{}",
        failure[0].message
    );
    assert!(hook.evaluate(&[("model", &large)], &Meter::new(DEFAULT_BUDGET)).is_ok());
    // A result past the budget uses it up: a cheap hook after it fails too.
    let meter = Meter::new(1_000_000);
    assert!(hook.evaluate(&[("model", &large)], &meter).is_err());
    let cheap = Environment::new().compile("1", "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    assert!(cheap.evaluate(&[("model", &large)], &meter).is_err());
    // Map keys are copied too.
    let keyed = json!({"name": "", "dbName": "", "docs": [], "tags": {"k".repeat(10_000): ""}});
    let tags = format!("[{}]", vec!["model.tags"; 500].join(", "));
    let hook = Environment::new().compile(&tags, "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    assert!(hook.evaluate(&[("model", &keyed)], &Meter::new(1_000_000)).is_err());
    // So are a function's arguments, before it runs: `json` writes its argument out whole, and a helper's are copied.
    let written = format!("size(json([{}]))", vec!["model"; 500].join(", "));
    let hook = Environment::new().compile(&written, "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    let failure = hook.evaluate(&[("model", &large)], &Meter::new(1_000_000)).unwrap_err();
    assert!(
        failure[0].message.starts_with("The hook exceeded its cost budget"),
        "{}",
        failure[0].message
    );
    let helper = Environment::new().helper("ignore", vec![Ty::Dyn], Ty::Null, |_| Ok(Value::Null));
    let passed = format!("ignore([{}])", vec!["model"; 500].join(", "));
    let hook = helper.compile(&passed, "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    assert!(hook.evaluate(&[("model", &large)], &Meter::new(1_000_000)).is_err());
    assert_eq!(hook.evaluate(&[("model", &large)], &Meter::new(DEFAULT_BUDGET)), Ok(Value::Null));
    assert_eq!(hook.path(), "/hook");
    // A `template` copies a field into each placeholder: nested ones can't outgrow the bound either.
    let mut source = "model.name".to_owned();
    for _ in 0..6 {
        source = format!("template('{{a}}{{a}}{{a}}{{a}}{{a}}{{a}}{{a}}{{a}}', {{'a': {source}}})");
    }
    let found = problems(&source, &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("expands to more than")), "{found:?}");
    // A `match` without cases still expands its subject.
    let mut nested = "model.name".to_owned();
    for _ in 0..12 {
        nested = format!("match({nested}, {{'a': 'x', 'b': 'y', 'c': 'z', 'd': 'w'}}, 'v')");
    }
    let found = problems(&format!("match({nested}, {{}}, 'v')"), &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("expands to more than")), "{found:?}");
    // A `template` that copies its field once grows linearly, and loads.
    let mut once = "model.name".to_owned();
    for _ in 0..15 {
        once = format!("template('{{a}}', {{'a': {once}}})");
    }
    assert_eq!(problems(&once, &Ty::Dyn), Vec::<String>::new());
    // Comprehensions nest only so deep: the checker reads each one's body several times.
    let comprehensions = |levels: usize| (0..levels).fold("1".to_owned(), |inner, _| format!("[1].map(x, {inner})"));
    assert_eq!(problems(&comprehensions(6), &Ty::Dyn), Vec::<String>::new());
    let deep = comprehensions(7);
    let found = problems(&deep, &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("comprehensions")), "{found:?}");
    assert_eq!(
        problems("model.docs.map(line, line.size()).filter(n, n > 0)", &Ty::Dyn),
        Vec::<String>::new()
    );
    // Escaped braces aren't placeholders: ten single copies load.
    let braced = (0..10).fold("'x'".to_owned(), |inner, _| format!("template('{{{{{{a}}}}}}', {{'a': {inner}}})"));
    assert_eq!(problems(&braced, &Ty::Dyn), Vec::<String>::new());
    // A template's every argument is expanded, whether it uses it or not.
    let found = problems(&format!("template('', {{}}, {nested})"), &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("expands to more than")), "{found:?}");
    // A long `cond` expands to a chain as deep as its entries.
    let conditions: Vec<String> = (0..300).map(|n| format!("model.name == '{n}': {n}")).collect();
    let found = problems(&format!("cond({{{}}}, 0)", conditions.join(", ")), &Ty::Dyn);
    assert!(
        found.iter().any(|message| message.contains("levels once its macros are expanded")),
        "{found:?}"
    );
    // A map whose keys aren't literal is a map, not a record: its values must have a JSON form too.
    assert!(problems("{model.name: bytes(model.name)}", &Ty::Dyn)[0].contains("JSON form"));
}

/// The module's hook entry point, natively: the input `tests/module.rs` holds the sandbox to.
#[test]
fn the_hook_entry_point_binds_its_variables() {
    use projections_comparator_rules::hook;
    let output = |input: Value| -> Value { serde_json::from_slice(&hook(input.to_string().as_bytes())).unwrap() };
    assert_eq!(output(json!({"source": "x + 1", "variables": {"x": 41}})), json!({"value": 42}));
    assert_eq!(output(json!({"source": "'constant'"})), json!({"value": "constant"}));
    assert!(output(json!({"source": "x"}))["error"].as_str().unwrap().contains("`x`"));
    assert!(
        output(json!({"source": "1", "variables": [1]}))["error"]
            .as_str()
            .unwrap()
            .contains("/variables")
    );
    assert!(output(json!({"variables": {}}))["error"].as_str().unwrap().contains("/source"));
}

#[test]
fn a_hook_reports_its_source_and_a_malformed_macro() {
    let hook = Environment::new().compile("model.name", "/hook", &scopes()[..1], &Ty::Dyn).unwrap();
    assert_eq!(hook.source(), "model.name");
    // A macro the expander rejects (a key written twice) fails to load, though the expression parses.
    let found = problems("match(model.name, {'a': 1, 'a': 2}, 0)", &Ty::Dyn);
    assert!(found.iter().any(|message| message.contains("appears twice")), "{found:?}");
}
