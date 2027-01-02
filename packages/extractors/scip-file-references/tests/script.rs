//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the index says,
//! and where its failures point.

use projections_extractor_scip::script::{Script, collect_script};
use projections_extractor_scip::{STAGE_GRAPH, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use protobuf::Message;
use scip::types::{Document, Index, Occurrence, SymbolRole};
use serde_json::{Value, json};
use std::fs;

const LIB: &str = "scip-typescript npm example 1.0.0 src/`lib.ts`/double().";
const APP: &str = "scip-typescript npm example 1.0.0 src/`app.ts`/main().";

fn occurrence(line: i32, symbol: &str, roles: i32) -> Occurrence {
    Occurrence {
        range: vec![line, 0, 6],
        symbol: symbol.into(),
        symbol_roles: roles,
        ..Default::default()
    }
}

fn document(path: &str, occurrences: Vec<Occurrence>) -> Document {
    Document {
        relative_path: path.into(),
        occurrences,
        ..Default::default()
    }
}

/// An index in which `app.ts` refers to `lib` (defined in `lib.ts`) and `util.ts` to `APP` (defined in `app.ts`).
fn index(lib: &str) -> Vec<u8> {
    let definition = SymbolRole::Definition as i32;
    let index = Index {
        documents: vec![
            document("src/app.ts", vec![occurrence(0, APP, definition), occurrence(1, lib, 0)]),
            document("src/lib.ts", vec![occurrence(0, lib, definition)]),
            document("src/util.ts", vec![occurrence(0, APP, 0)]),
        ],
        ..Default::default()
    };
    index.write_to_bytes().unwrap()
}

/// What `run` makes of a repository with `index.scip` (in which `lib` is `lib.ts`'s symbol), in a run `trusted` or not:
/// the normalized extraction as the extractor writes it, or its failure, and the warnings either way.
fn run_with(lib: &str, trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    run_in(json!({"index": "index.scip", "team": "platform"}), lib, trusted, run)
}

/// What `run` makes of that repository, with the definition's `inputs`.
fn run_in(
    inputs: Value,
    lib: &str,
    trusted: bool,
    run: impl FnOnce(&Context) -> anyhow::Result<Value>,
) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let root = tempfile::tempdir().unwrap();
    for file in ["src/app.ts", "src/lib.ts", "src/util.ts"] {
        fs::create_dir_all(root.path().join(file).parent().unwrap()).unwrap();
        fs::write(root.path().join(file), "export {}\n").unwrap();
    }
    fs::write(root.path().join("index.scip"), index(lib)).unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": inputs});
    let process = Process {
        trusted,
        ..Process::new(root.path())
    };
    let context = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    let extraction = run(&context)
        .and_then(|extraction| context.finish(extraction))
        .map(|extraction| projections_engine::normalize(&extraction, "").unwrap());
    (extraction, context.warnings())
}

fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    run_with(LIB, trusted, run)
}

/// The extraction `source`, a script named `extract.star`, composes, in a trusted run.
fn scripted(source: &str) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let script = Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    };
    run_on(true, |cx| collect_script(cx, &script))
}

/// The first diagnostic of the failure `source` ends with.
fn first(source: &str) -> Diagnostic {
    let error = scripted(source).0.expect_err("the script should fail");
    let failed = error
        .downcast_ref::<Failed>()
        .unwrap_or_else(|| panic!("not a reported failure: {error:#}"));
    failed.first.clone().expect("a first diagnostic")
}

fn files(extraction: &Value) -> Vec<&Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "file")
        .collect()
}

/// A team's convention: it owns every file, and leaves out the one whose ID sorts first.
const TEAMS: &str = r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/teams", teams(inputs["team"]), needs = [scip.GUARANTEES.GRAPH_DRAWN]))

def teams(team):
    def run(context):
        context.remove(sorted([file["id"] for file in context.entities(kind = "file")])[0])
        for file in context.entities(kind = "file"):
            context.value(file["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let first = database
            .entities
            .iter()
            .filter_map(|entity| entity["id"].as_str())
            .min()
            .unwrap()
            .to_owned();
        database.entities.retain(|entity| entity["id"] != first.as_str());
        database
            .relationships
            .retain(|edge| edge["from"] != first.as_str() && edge["to"] != first.as_str());
        for entity in &mut database.entities {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, _) = scripted(TEAMS);
    let (rust, _) = run_on(true, |cx| extract(cx, |options| defaults(options).after(STAGE_GRAPH, [teams()])));
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let (script, built_in) = (script.unwrap(), built_in.unwrap());
    assert_eq!(script, rust.unwrap());
    assert_eq!(files(&script).len() + 1, files(&built_in).len());
    assert!(files(&script).iter().all(|file| file["data"]["team"] == "platform"));
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_index_says() {
    // What the index says of a reference is never a script's, on any item.
    let failed = first(
        r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "file")[0]["id"], "symbolCount", 0)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"symbolCount\" is a value"), "{}", failed.message);

    // Nor does a script take an ID the built-in gives a file, as one another revision's index draws.
    let failed = first(
        r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/add", add))

def add(context):
    context.add({"id": "file:src%2Fother.ts", "kind": "file", "label": "src/other.ts"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);

    // Nor relate its own entities by an ID the built-in gives a reference, as one another revision's index draws.
    let failed = first(
        r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/relate", relate))

def relate(context):
    context.add({"id": "src/a.ts", "kind": "note", "label": "a"})
    context.add({"id": "src/b.ts", "kind": "note", "label": "b"})
    context.relate("references", "src/a.ts", "src/b.ts")
"#,
    );
    assert_eq!(failed.line, Some(10), "{}", failed.message);
    assert!(
        failed.message.contains("draws every \"references\" relationship"),
        "{}",
        failed.message
    );

    // Even between files the index draws: a reference's ID names them by their paths, so this one's would name another
    // revision's reference between files named `file:src%2Flib.ts` and `file:src%2Futil.ts`.
    let failed = first(
        r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/relate", relate))

def relate(context):
    context.relate("references", "file:src%2Flib.ts", "file:src%2Futil.ts")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(
        failed.message.contains("draws every \"references\" relationship"),
        "{}",
        failed.message
    );
}

#[test]
fn a_revision_without_the_index_is_absent_whatever_a_script_adds() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).after(scip.GRAPH, stage("acme/add", add))

def add(context):
    context.add({"id": "team:platform", "kind": "team", "label": "platform"})
"#
        .to_owned(),
    };
    let (extraction, _) = run_in(json!({"index": "missing.scip"}), LIB, true, |cx| collect_script(cx, &script));
    let extraction = extraction.unwrap();
    assert_eq!(extraction["presence"], "absent", "{extraction}");
    assert!(extraction["entities"].as_array().unwrap().is_empty(), "{extraction}");
}

#[test]
fn a_script_runs_the_indexer_only_as_the_definition_s_inputs_say() {
    // The definition reads a committed index, so the CLI checks no program for it.
    let (result, _) = scripted(
        "load('@projections/scip', 'scip')\n\ndef pipeline(options, inputs):\n    return scip.defaults(options).replace(scip.INDEX, scip.index(indexer = ['scip-typescript', 'index']))\n",
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs the SCIP indexer with options the definition's inputs don't name"),
        "{error}"
    );
    // Reading the same index another way runs nothing.
    let (result, _) = scripted(
        "load('@projections/scip', 'scip')\n\ndef pipeline(options, inputs):\n    return scip.defaults(options).replace(scip.INDEX, scip.index(index = 'index.scip'))\n",
    );
    let extraction = result.unwrap();
    assert!(!files(&extraction).is_empty(), "{extraction}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/scip", "scip")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scip.defaults(options).before(scip.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed =
        first("load('@projections/scip', 'scip')\n\ndef pipeline(options, inputs):\n    return [scip.documents(root = '../outside')]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.root"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: "fail('never runs')\n".to_owned(),
    };
    let (result, _) = run_on(false, |cx| collect_script(cx, &script));
    let error = format!("{:#}", result.unwrap_err());
    assert!(error.contains("--trust"), "{error}");
}

#[test]
fn a_symbol_that_starts_with_the_integer_mark_is_written_as_the_index_has_it() {
    let (extraction, _) = run_with("\u{E000}1", true, |cx| extract(cx, defaults));
    let extraction = extraction.unwrap();
    let to_lib = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["to"] == "file:src%2Flib.ts")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(to_lib["data"]["symbols"], json!(["\u{E000}1"]), "{to_lib}");
}

#[test]
fn what_an_earlier_stage_draws_is_written_as_it_marked_it() {
    let big = Stage::new("acme/big", |database| {
        for id in ["team:a", "team:b"] {
            database.entities.push(json!({"id": id, "kind": "team", "label": id}));
        }
        let data = projections_extractor_sdk::numbers::parse(r#"{"size":18446744073709551616}"#)?;
        database
            .relationships
            .push(json!({"id": "owns:a:b", "kind": "owns", "from": "team:a", "to": "team:b", "data": data}));
        Ok(())
    });
    let (extraction, _) = run_on(true, |cx| extract(cx, |options| defaults(options).before(STAGE_GRAPH, [big])));
    let extraction = extraction.unwrap();
    let owns = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["kind"] == "owns")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(owns["data"]["size"], json!({"exactNumber": "18446744073709551616"}), "{owns}");
}

#[test]
fn the_readme_s_script_runs() {
    let readme = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let block = readme
        .split("```python\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the README's script");
    let (extraction, _) = scripted(block);
    extraction.unwrap();
}
