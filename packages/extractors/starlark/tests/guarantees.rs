//! The guarantees family of the SDK conformance suite (decision 0231), as a script composes it: each case of
//! `packages/schemas/fixtures/sdk/guarantees.json` as a script's pipeline over a built-in whose stages are the case's
//! own, with the stages its operations add the script's.

use anyhow::{Result, bail, ensure};
use projections_extractor_sdk::Failed;
use projections_extractor_sdk::pipeline::{self, Plain};
use projections_extractor_starlark::{Binding, Composed, Declared, Runtime, Script, builtin_stage, compose, make_stages, new_pipeline};
use serde_json::{Value, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::{Heap, Value as StarlarkValue};
use std::cell::RefCell;

type Guarantee = pipeline::Guarantee<Plain<Vec<String>>>;
type Stage = pipeline::Stage<Plain<Vec<String>>>;

/// The stage every guarantee case's built-in has, which the script adds a stage named by the guarantee after.
const ANCHOR: &str = "anchor";

thread_local! {
    /// The built-in's stages, as the running case names them.
    static BUILTIN: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    /// The running case.
    static CASE: RefCell<Value> = const { RefCell::new(Value::Null) };
}

const BINDING: Binding = Binding {
    extractor: "conformance",
    module: "@projections/conformance",
    symbol: "builtin",
    version: 0,
    members: conformance_module,
    declarations,
};

/// The name of the stage `spec`: a name, or `{name, gives, needs, checks}`.
fn name(spec: &Value) -> &str {
    spec.as_str().or_else(|| spec["name"].as_str()).unwrap_or_default()
}

/// The values of the guarantees `spec` declares under `key` (`gives` or `needs`).
fn values<'s>(spec: &'s Value, key: &str) -> impl Iterator<Item = &'s str> {
    spec[key].as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// What the built-in's stages give and need.
fn declarations() -> Vec<Declared> {
    BUILTIN.with_borrow(|stages| {
        stages
            .iter()
            .map(|spec| Declared {
                stage: name(spec).to_owned(),
                gives: values(spec, "gives").map(str::to_owned).collect(),
                needs: values(spec, "needs").map(str::to_owned).collect(),
            })
            .collect()
    })
}

#[starlark_module]
fn conformance_module(builder: &mut GlobalsBuilder) {
    /// The built-in's pipeline: the case's stages.
    fn defaults<'v>(heap: Heap<'v>) -> anyhow::Result<StarlarkValue<'v>> {
        let names: Vec<String> = BUILTIN.with_borrow(|stages| stages.iter().map(|spec| name(spec).to_owned()).collect());
        Ok(new_pipeline(
            heap,
            names.iter().map(|name| builtin_stage(heap, name, json!({}))).collect(),
        ))
    }
}

/// A Starlark string literal of `text`.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

/// A Starlark list of the quoted values `spec` declares under `key`.
fn list(spec: &Value, key: &str) -> String {
    format!("[{}]", values(spec, key).map(quoted).collect::<Vec<_>>().join(", "))
}

/// The script's stage `spec`, as `stage(...)`. A script's stage carries no check of its own: its guarantees are checked
/// as the built-in's are.
fn script_stage(spec: &Value) -> String {
    assert!(spec.get("checks").is_none(), "a script's stage declares no check");
    format!(
        "stage({}, run, gives = {}, needs = {})",
        quoted(name(spec)),
        list(spec, "gives"),
        list(spec, "needs")
    )
}

/// The script for `case`: its `pipeline` is the built-in's, with each of the case's operations, in order.
fn script(case: &Value) -> String {
    let mut body = String::from("    composed = builtin.defaults()\n");
    if let Some(parts) = case.get("guarantee") {
        let part = |at: usize| quoted(parts[at].as_str().unwrap());
        body += &format!(
            "    composed = composed.after({}, stage(guarantee({}, {}), run))\n",
            quoted(ANCHOR),
            part(0),
            part(1)
        );
    }
    for operation in case["operations"].as_array().into_iter().flatten() {
        let (kind, target) = (operation[0].as_str().unwrap(), quoted(operation[1].as_str().unwrap()));
        let stages = |value: &Value| value.as_array().unwrap().iter().map(script_stage).collect::<Vec<_>>().join(", ");
        body += &match kind {
            "before" | "after" => format!("    composed = composed.{kind}({target}, {})\n", stages(&operation[2])),
            "replace" => format!("    composed = composed.replace({target}, {})\n", script_stage(&operation[2])),
            "without" => format!("    composed = composed.without({target})\n"),
            other => panic!("no operation {other}"),
        };
    }
    format!(
        "load(\"@projections/conformance\", \"builtin\")\nload(\"@projections/sdk/extractor\", \"guarantee\", \"stage\")\n\ndef run(context):\n    pass\n\ndef pipeline(options, inputs):\n{body}    return composed\n"
    )
}

/// A stage that records its name as it runs: the stage named `fails` fails.
fn recording(name: &str) -> Stage {
    let named = name.to_owned();
    Stage::new(name, move |ran: &mut Vec<String>| {
        ensure!(named != "fails", "the stage `fails` ran");
        ran.push(named.clone());
        Ok(())
    })
}

/// The guarantee whose value is `value`, as the built-in's stage `spec` gives it: checked when its `checks` name the
/// stage whose having run makes it hold.
fn checked(spec: &Value, value: &str) -> Guarantee {
    let guarantee = Guarantee::from_value(value);
    match spec["checks"][value].as_str() {
        Some(stage) => {
            let stage = stage.to_owned();
            guarantee.checked(move |ran: &Vec<String>| ran.contains(&stage))
        }
        None => guarantee,
    }
}

/// What `failure` says: a script's failure, its first diagnostic; anything else, itself.
fn said(failure: &anyhow::Error) -> String {
    let first = failure.downcast_ref::<Failed>().and_then(|failed| failed.first.as_ref());
    first.map_or_else(|| format!("{failure:#}"), |diagnostic| diagnostic.message.clone())
}

/// Where a case failed: composing the script's pipeline, or making and running its stages.
#[derive(Debug, PartialEq)]
enum Phase {
    Composing,
    Running,
}

/// The case's answer: the stages' names, as composed or as they ran, or what's wrong and where.
fn answer(case: &Value) -> Result<Value, (Phase, anyhow::Error)> {
    let script = Script {
        path: "conformance.star".to_owned(),
        source: script(case),
    };
    let (stages, runtime) = compose(&script, &BINDING, &json!({}), &json!({})).map_err(|error| (Phase::Composing, error))?;
    ran(stages, &runtime).map_err(|error| (Phase::Running, error))
}

/// The stages' names, as the built-in makes `stages` and checks or runs them.
fn ran(stages: Vec<Composed>, runtime: &Runtime) -> Result<Value> {
    let case = CASE.with_borrow(Clone::clone);
    let specs = BUILTIN.with_borrow(Clone::clone);
    let known: Vec<Guarantee> = specs
        .iter()
        .flat_map(|spec| values(spec, "gives").map(|value| checked(spec, value)))
        .collect();
    let made = make_stages(stages, runtime, &known, |composed, _| {
        Ok(match composed {
            Composed::Builtin { name: built, .. } => {
                let Some(spec) = specs.iter().find(|spec| name(spec) == built) else {
                    bail!("no built-in stage {built}");
                };
                let mut stage = recording(&built);
                for value in values(spec, "gives") {
                    stage = stage.gives(&checked(spec, value));
                }
                for value in values(spec, "needs") {
                    stage = stage.needs(&Guarantee::from_value(value));
                }
                stage
            }
            Composed::Script { name, .. } => recording(&name),
        })
    })?;
    let composed = pipeline::Pipeline::from(made);
    if case["run"].as_bool().unwrap_or_default() {
        let mut ran = Vec::new();
        composed.run(&mut ran)?;
        return Ok(json!(ran));
    }
    composed.check()?;
    Ok(json!(composed.names()))
}

#[test]
fn a_script_composes_guarantees_as_every_sdk_does() {
    let family: Value = serde_json::from_str(include_str!("../../../schemas/fixtures/sdk/guarantees.json")).unwrap();
    let cases = family["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let builtin = match case.get("stages") {
            Some(stages) => stages.as_array().unwrap().clone(),
            None => vec![json!(ANCHOR)],
        };
        BUILTIN.set(builtin);
        CASE.set(case.clone());
        match (case.get("expected"), case.get("error"), answer(case)) {
            (Some(expected), _, Ok(answer)) => {
                // A guarantee case's answer is the name of the stage after the anchor: the guarantee's value.
                let answer = if case.get("guarantee").is_some() {
                    answer[1].clone()
                } else {
                    answer
                };
                assert_eq!(&answer, expected, "{id}");
            }
            (_, Some(error), Err((failed, failure))) => {
                let message = said(&failure);
                assert!(message.contains(error.as_str().unwrap()), "{id}: {message}");
                // What's wrong with the composition is the script's, found as it composes; only a broken promise waits
                // for its stage to run.
                let broken = message.contains("doesn't hold once it has run");
                let expected = if broken { Phase::Running } else { Phase::Composing };
                assert_eq!(failed, expected, "{id}: {message}");
            }
            (_, _, answer) => panic!("{id}: {answer:?}"),
        }
    }
}

#[test]
fn a_script_s_stage_keeps_every_check_of_a_guarantee_the_built_in_gives() {
    BUILTIN.set(vec![json!({"name": "b", "gives": ["p/guarantee/x"]})]);
    let script = Script {
        path: "conformance.star".to_owned(),
        source: "load(\"@projections/conformance\", \"builtin\")\nload(\"@projections/sdk/extractor\", \"stage\")\n\ndef run(context):\n    pass\n\ndef pipeline(options, inputs):\n    return builtin.defaults().after(\"b\", stage(\"mine\", run, gives = [\"p/guarantee/x\"]))\n".to_owned(),
    };
    let (stages, runtime) = compose(&script, &BINDING, &json!({}), &json!({})).unwrap();
    // The built-in declares the guarantee twice, the first without a check: each check holds only once `b` is the
    // latest stage to run.
    let x = Guarantee::from_value("p/guarantee/x");
    let known = [x.clone(), x.checked(|ran: &Vec<String>| ran.last().is_some_and(|last| last == "b"))];
    let made = make_stages(stages, &runtime, &known, |composed, _| Ok(recording(composed.name()))).unwrap();
    let failure = pipeline::Pipeline::from(made).run(&mut Vec::new()).unwrap_err();
    // The script's failure, in its stage.
    let failed = failure.downcast_ref::<Failed>().expect("a script's failure");
    let first = failed.first.as_ref().expect("a first diagnostic");
    assert_eq!(first.message, "`mine` gives `p/guarantee/x`, which doesn't hold once it has run");
    assert_eq!(first.code.as_deref(), Some("script/runtime"));
    assert!(failed.summary.contains("failed in its stage mine"), "{}", failed.summary);
}
