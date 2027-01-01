//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the server lists,
//! and where its failures point. The fixture server is a small Node script, so these tests need Node.

use projections_extractor_mcp::script::{Script, collect_script};
use projections_extractor_mcp::{Pipeline, STAGE_ENTITIES, Stage, defaults, extract};
use projections_extractor_sdk::{Context, Diagnostic, Failed, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// The tool the conventions below leave out.
const DELETE: &str = "tool:delete_note";

/// What `run` makes of the fixture server's later revision, started as its configuration says, in a run `trusted` or
/// not: the extraction, or its failure.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/notes/after")
        .canonicalize()
        .unwrap();
    let inputs = json!({"configuration": {"file": ".vscode/mcp.json", "server": "notes"}, "team": "platform"});
    let definition = json!({"id": "notes", "extractor": "mcp-server", "inputs": inputs, "tokens": {"estimator": "1"}});
    let cx = if trusted {
        testing::trusted(&root, definition)
    } else {
        testing::context(&root, definition)
    };
    let cx = cx.with_environment(testing::tool_environment());
    testing::extract(&cx, run)
}

/// The extraction `source`, a script named `extract.star`, composes, in a trusted run.
fn scripted(source: &str) -> anyhow::Result<Value> {
    let script = Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    };
    run_on(true, |cx| collect_script(cx, &script))
}

/// The first diagnostic of the failure `source` ends with.
fn first(source: &str) -> Diagnostic {
    let error = scripted(source).expect_err("the script should fail");
    let failed = error
        .downcast_ref::<Failed>()
        .unwrap_or_else(|| panic!("not a reported failure: {error:#}"));
    failed.first.clone().expect("a first diagnostic")
}

fn of_kind<'e>(extraction: &'e Value, kind: &str) -> Vec<&'e Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == kind)
        .collect()
}

/// A team's convention: it owns every tool, and leaves out the one that deletes notes.
const TEAMS: &str = r#"load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).after(mcp.ENTITIES, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove("tool:delete_note")
        for tool in context.entities(kind = "tool"):
            context.value(tool["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |results| {
        results.entities.retain(|entity| entity["id"] != DELETE);
        for entity in results.entities.iter_mut().filter(|entity| entity["kind"] == "tool") {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let script = scripted(TEAMS).unwrap();
    let rust = run_on(true, |cx| extract(cx, |options| defaults(options).after(STAGE_ENTITIES, [teams()]))).unwrap();
    let built_in = run_on(true, |cx| extract(cx, defaults)).unwrap();
    assert_eq!(script, rust);
    assert_eq!(of_kind(&script, "tool").len() + 1, of_kind(&built_in, "tool").len());
    assert!(of_kind(&script, "tool").iter().all(|tool| tool["data"]["team"] == "platform"));
}

#[test]
fn a_script_relates_the_declarations_and_never_changes_what_the_server_lists() {
    let extraction = scripted(
        r#"load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).after(mcp.ENTITIES, stage("acme/relate", relate))

def relate(context):
    context.relate("reads", "prompt:summarize_note", "tool:get_note")
"#,
    )
    .unwrap();
    assert_eq!(extraction["relationships"][0]["kind"], "reads", "{extraction}");

    let failed = first(
        r#"load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).after(mcp.ENTITIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value("tool:get_note", "description", "Reads a note.")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"description\" is a value"), "{}", failed.message);

    // No tool the fixture lists has an output schema, and a script can't give one.
    let failed = first(
        r#"load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).after(mcp.ENTITIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value("tool:get_note", "outputSchema", "object")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"outputSchema\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_starts_the_server_only_as_the_definition_s_inputs_say() {
    let error = format!(
        "{:#}",
        scripted("load('@projections/mcp', 'mcp')\n\ndef pipeline(options, inputs):\n    return mcp.defaults(options).replace(mcp.LAUNCH, mcp.launch(command = ['node', 'server.mjs']))\n")
            .unwrap_err()
    );
    assert!(
        error.contains("runs the server with options the definition's inputs don't name"),
        "{error}"
    );
}

#[test]
fn a_description_that_starts_with_the_integer_mark_is_written_as_the_server_lists_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes/after");
    let definition = json!({"id": "notes", "extractor": "mcp-server", "inputs": {"command": ["node"]}, "tokens": {"estimator": "1"}});
    let cx = testing::context(&root, definition);
    // What the list stage would have read from the server.
    let listed = Stage::new("acme/listed", |results| {
        let tool = json!({"name": "odd", "description": "\u{E000}1", "inputSchema": {"type": "object"}});
        results.surface.tools.push(tool);
        results.draw()
    });
    let extraction = testing::extract(&cx, |cx| extract(cx, |_| Pipeline::from(vec![listed]))).unwrap();
    let tool = of_kind(&extraction, "tool")[0];
    assert_eq!(tool["data"]["description"], "\u{E000}1", "{tool}");

    // So is what its initialization answer says: its instructions, and its name and title.
    let initialized = Stage::new("acme/initialized", |results| {
        results.surface.server = json!({"name": "notes", "title": "\u{E000}1"});
        results.surface.instructions = Some("\u{E000}1".to_owned());
        Ok(())
    });
    let extraction = testing::extract(&cx, |cx| extract(cx, |_| Pipeline::from(vec![initialized]))).unwrap();
    assert_eq!(extraction["metadata"]["instructions"], "\u{E000}1", "{extraction}");
    assert_eq!(extraction["metadata"]["server"]["title"], "\u{E000}1", "{extraction}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/mcp", "mcp")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return mcp.defaults(options).before(mcp.ENTITIES, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first("load('@projections/mcp', 'mcp')\n\ndef pipeline(options, inputs):\n    return [mcp.launch(command = [])]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.command"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: "fail('never runs')\n".to_owned(),
    };
    let error = run_on(false, |cx| collect_script(cx, &script)).unwrap_err();
    assert!(format!("{error:#}").contains("--trust"), "{error:#}");
}

#[test]
fn the_readme_s_script_runs() {
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    let block = readme
        .split("```python\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("a Starlark block in the README");
    scripted(block).unwrap();
}
