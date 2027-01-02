//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same stage in Rust does), that a script never runs a command of its own, what it
//! may change of what the commands printed, and where its failures point. The commands are answered by the tests, so
//! they run on every platform.

use projections_extractor_command_results::script::{Script, collect_script};
use projections_extractor_command_results::{STAGE_RUN, Stage, defaults, extract};
use projections_extractor_sdk::Output;
use projections_extractor_sdk::{Context, Failed, testing};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// What the definition's commands print, by their program: a report with a line that changes on every run.
fn printed(program: &str) -> String {
    match program {
        "report" => "Generated at 2027-01-01T10:00:00Z\nrows: 3\n".to_owned(),
        "mark" => "\u{E000}1".to_owned(),
        _ => "version 1.2.3\n".to_owned(),
    }
}

/// What `run` makes of a definition with `commands`, in a run `trusted` or not, and each argv the extractor ran.
fn run_with(
    commands: Value,
    trusted: bool,
    run: impl FnOnce(&Context) -> anyhow::Result<Value>,
) -> (anyhow::Result<Value>, Vec<Vec<String>>) {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "reports", "extractor": "command-output", "inputs": {"commands": commands}});
    let cx = if trusted {
        testing::trusted(root.path(), definition)
    } else {
        testing::context(root.path(), definition)
    };
    let ran = Arc::new(Mutex::new(vec![]));
    let calls = Arc::clone(&ran);
    let cx = cx.with_tools(move |call| {
        calls.lock().unwrap().push(call.argv.to_vec());
        Ok(Output {
            stdout: printed(&call.argv[0]),
            stderr: String::new(),
        })
    });
    let extraction = testing::extract(&cx, run).map(|extraction| projections_engine::normalize(&extraction, "").unwrap());
    let ran = ran.lock().unwrap().clone();
    (extraction, ran)
}

/// The definition's commands: a report and a version.
fn commands() -> Value {
    json!([
        {"id": "report", "label": "Report", "command": ["report", "--all"]},
        {"id": "version", "label": "Version", "command": ["tool", "--version"]},
    ])
}

fn script(source: &str) -> Script {
    Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    }
}

/// The extraction `source`, a script named `extract.star`, composes, in a trusted run, and each argv it ran.
fn scripted(source: &str) -> (anyhow::Result<Value>, Vec<Vec<String>>) {
    run_with(commands(), true, |cx| collect_script(cx, &script(source)))
}

/// The first diagnostic of the failure `source` ends with.
fn first(source: &str) -> projections_extractor_sdk::Diagnostic {
    let error = scripted(source).0.expect_err("the script should fail");
    let failed = error
        .downcast_ref::<Failed>()
        .unwrap_or_else(|| panic!("not a reported failure: {error:#}"));
    failed.first.clone().expect("a first diagnostic")
}

/// The entity `output:<id>`'s data.
fn data<'e>(extraction: &'e Value, id: &str) -> &'e Value {
    let id = format!("output:{id}");
    let entity = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id.as_str())
        .unwrap_or_else(|| panic!("no {id}: {extraction}"));
    &entity["data"]
}

/// A team's convention: a report's generation time changes on every run, so it's left out, and each output names its
/// owner.
const STEADY: &str = r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.RUN, stage("acme/steady", steady, needs = [results.GUARANTEES.OUTPUTS_CAPTURED]))

def steady(context):
    for output in context.outputs():
        lines = [line for line in output["text"].split("\n") if not line.startswith("Generated at ")]
        context.text(output["id"], "\n".join(lines))
        context.value(output["id"], "owner", "data-platform")
"#;

/// [`STEADY`] as a Rust stage.
fn steady() -> Stage {
    Stage::new("acme/steady", |results| {
        for captured in &mut results.captured {
            let lines: Vec<&str> = captured
                .text
                .split('\n')
                .filter(|line| !line.starts_with("Generated at "))
                .collect();
            captured.text = lines.join("\n");
            captured.data.insert("owner".into(), json!("data-platform"));
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, ran) = scripted(STEADY);
    let (rust, _) = run_with(commands(), true, |cx| {
        extract(cx, |options| defaults(options).after(STAGE_RUN, [steady()]))
    });
    let script = script.unwrap();
    assert_eq!(script, rust.unwrap());
    assert_eq!(data(&script, "report")["text"], "rows: 3\n");
    assert_eq!(data(&script, "version")["owner"], "data-platform");
    // It runs the definition's commands, as the definition names them, and nothing else.
    assert_eq!(ran, [vec!["report", "--all"], vec!["tool", "--version"]]);
}

#[test]
fn a_script_never_runs_a_command_of_its_own() {
    let (result, ran) = scripted(
        r#"load("@projections/command-results", "results")

def pipeline(options, inputs):
    return results.defaults({"commands": [{"id": "mine", "label": "Mine", "command": ["curl", "example.com"]}]})
"#,
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs its commands with options the definition's inputs don't name"),
        "{error}"
    );
    assert!(ran.is_empty(), "{ran:?}");
}

#[test]
fn a_script_shapes_what_was_printed_but_never_sets_what_was_drawn_from_it() {
    let failed = first(
        r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.RUN, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value("report", "presentation", "prose")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"presentation\" is what"), "{}", failed.message);

    // A replaced text is checked as a command's own output is.
    let failed = first(
        r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.RUN, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.text("report", "\x1b[31mred")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("control characters"), "{}", failed.message);

    // A stage that removes an output leaves it out.
    let (extraction, _) = scripted(
        r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.RUN, stage("acme/remove", remove))

def remove(context):
    context.remove("version")
"#,
    );
    assert_eq!(extraction.unwrap()["entities"].as_array().unwrap().len(), 1);
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).before(results.RUN, stage("acme/early", early))

def early(context):
    context.outputs()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first(
        r#"load("@projections/command-results", "results")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return results.defaults(options).after(results.ENTITIES, stage("acme/late", late))

def late(context):
    context.text("report", "late")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage before it"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let (result, ran) = run_with(commands(), false, |cx| collect_script(cx, &script("fail('never runs')\n")));
    let error = format!("{:#}", result.unwrap_err());
    assert!(error.contains("--trust"), "{error}");
    assert!(ran.is_empty(), "{ran:?}");
}

#[test]
fn output_that_starts_with_the_integer_mark_is_written_as_the_command_printed_it() {
    let commands = json!([{"id": "mark", "label": "Mark", "command": ["mark"]}]);
    let (extraction, _) = run_with(commands, true, |cx| extract(cx, defaults));
    assert_eq!(data(&extraction.unwrap(), "mark")["text"], json!("\u{E000}1"));
}

#[test]
fn the_readme_s_script_runs() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let block = readme
        .split("```python\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the README's script");
    let (extraction, _) = scripted(block);
    let extraction = extraction.unwrap();
    assert!(
        extraction["entities"].as_array().is_some_and(|entities| !entities.is_empty()),
        "{extraction}"
    );
}
