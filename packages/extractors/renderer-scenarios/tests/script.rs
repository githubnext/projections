//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same stage in Rust does), what a script may change of what the documents say, and
//! where its failures point.

use projections_extractor_scenario_catalog::script::{Script, collect_script};
use projections_extractor_scenario_catalog::{STAGE_ENTITIES, Stage, defaults, extract};
use projections_extractor_sdk::{Context, Diagnostic, Failed, testing};
use serde_json::{Value, json};
use std::fs;

/// An extraction a scenario shows: services named `ids`.
fn graph(ids: &[&str]) -> Value {
    json!({"protocolVersion": 0, "schema": "graph/v0",
        "entities": ids.iter().map(|id| json!({"id": id, "kind": "service", "label": id})).collect::<Vec<_>>(),
        "relationships": []})
}

/// What `run` makes of a repository with a scenarios document whose first scenario is described as `description`, in a
/// run `trusted` or not: the normalized extraction as the extractor writes it, or its failure.
fn run_with(description: &str, trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    let root = tempfile::tempdir().unwrap();
    let document = json!({
        "format": "projections.scenarios", "version": 0, "title": "Graph", "renderer": "graph",
        "scenarios": [
            {"id": "one", "title": "One service", "group": "Basics", "description": description, "extraction": graph(&["api"])},
            {"id": "two", "title": "Two services", "group": "Growth", "extraction": graph(&["api", "web"])}
        ]
    });
    let path = root.path().join("renderers/graph/scenarios.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, document.to_string()).unwrap();
    let definition = json!({"id": "gallery", "extractor": "renderer-scenarios", "renderer": "gallery"});
    let cx = if trusted {
        testing::trusted(root.path(), definition)
    } else {
        testing::context(root.path(), definition)
    };
    testing::extract(&cx, run).map(|extraction| projections_engine::normalize(&extraction, "").unwrap())
}

fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    run_with("A single service.", trusted, run)
}

fn script(source: &str) -> Script {
    Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    }
}

/// The extraction `source`, a script named `extract.star`, composes, in a trusted run.
fn scripted(source: &str) -> anyhow::Result<Value> {
    run_on(true, |cx| collect_script(cx, &script(source)))
}

/// The first diagnostic of the failure `source` ends with.
fn first(source: &str) -> Diagnostic {
    let error = scripted(source).expect_err("the script should fail");
    let failed = error
        .downcast_ref::<Failed>()
        .unwrap_or_else(|| panic!("not a reported failure: {error:#}"));
    failed.first.clone().expect("a first diagnostic")
}

/// The entity `id`, or `None`.
fn entity<'e>(extraction: &'e Value, id: &str) -> Option<&'e Value> {
    extraction["entities"].as_array().unwrap().iter().find(|entity| entity["id"] == id)
}

/// A team's convention: each scenario shows the team that reviews its group.
const REVIEWERS: &str = r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

REVIEWERS = {"Basics": "docs", "Growth": "design"}

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/reviewers", reviewers))

def reviewers(context):
    for scenario in context.entities(kind = "scenario"):
        team = REVIEWERS.get(scenario["data"]["group"])
        if team:
            context.value(scenario["id"], "reviewer", team)
"#;

/// [`REVIEWERS`] as a Rust stage.
fn reviewers() -> Stage {
    Stage::new("acme/reviewers", |catalog| {
        for entity in catalog.entities.iter_mut().filter(|entity| entity["kind"] == "scenario") {
            let team = match entity["data"]["group"].as_str() {
                Some("Basics") => "docs",
                Some("Growth") => "design",
                _ => continue,
            };
            entity["data"]["reviewer"] = json!(team);
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let script = scripted(REVIEWERS).unwrap();
    let rust = run_on(true, |cx| {
        extract(cx, |options| defaults(options).after(STAGE_ENTITIES, [reviewers()]))
    })
    .unwrap();
    assert_eq!(script, rust);
    let one = entity(&script, "scenario:renderers%2Fgraph%2Fscenarios.json:one").unwrap_or_else(|| panic!("{script}"));
    assert_eq!(one["data"]["reviewer"], "docs");
}

#[test]
fn a_script_removes_a_document_with_its_scenarios() {
    let extraction = scripted(
        r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/drafts", drafts))

def drafts(context):
    for document in context.entities(kind = "scenarios"):
        context.remove(document["id"])
"#,
    )
    .unwrap();
    assert!(extraction["entities"].as_array().unwrap().is_empty(), "{extraction}");
    assert!(extraction["relationships"].as_array().unwrap().is_empty(), "{extraction}");
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_documents_say() {
    let failed = first(
        r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value("scenario:renderers%2Fgraph%2Fscenarios.json:one", "group", "Other")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"group\" is a value"), "{}", failed.message);

    // Nor does it say which document contains which scenario.
    let failed = first(
        r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/move", move))

def move(context):
    context.add({"id": "team:docs", "kind": "team", "label": "Docs"})
    context.relate("contains", "team:docs", "scenario:renderers%2Fgraph%2Fscenarios.json:one")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(
        failed.message.contains("draws every \"contains\" relationship"),
        "{}",
        failed.message
    );

    // Nor take an ID the built-in gives a scenario, as another revision's document draws.
    let failed = first(
        r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).after(scenarios.ENTITIES, stage("acme/add", add))

def add(context):
    context.add({"id": "scenario:renderers%2Fgraph%2Fscenarios.json:three", "kind": "scenario", "label": "Three"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/scenario-catalog", "scenarios")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return scenarios.defaults(options).before(scenarios.ENTITIES, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    // A factory reads its options as the definition's inputs of the same names.
    let failed = first(
        "load('@projections/scenario-catalog', 'scenarios')\n\ndef pipeline(options, inputs):\n    return [scenarios.files(include = 'docs')]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.include"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let error = format!(
        "{:#}",
        run_on(false, |cx| collect_script(cx, &script("fail('never runs')\n"))).unwrap_err()
    );
    assert!(error.contains("--trust"), "{error}");
}

#[test]
fn a_description_that_starts_with_the_integer_mark_is_written_as_the_document_has_it() {
    let extraction = run_with("\u{E000}1", true, |cx| extract(cx, defaults)).unwrap();
    let one = entity(&extraction, "scenario:renderers%2Fgraph%2Fscenarios.json:one").unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(one["data"]["description"], json!("\u{E000}1"));
}

#[test]
fn the_readme_s_script_runs() {
    let readme = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let block = readme
        .split("```python\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the README's script");
    let extraction = scripted(block).unwrap();
    assert!(
        extraction["entities"].as_array().is_some_and(|entities| !entities.is_empty()),
        "{extraction}"
    );
}
