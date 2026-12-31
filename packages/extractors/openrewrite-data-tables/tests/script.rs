//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the tables say,
//! and where its failures point.

use projections_extractor_openrewrite::script::{Script, collect_script};
use projections_extractor_openrewrite::{STAGE_DEPENDENCIES, Stage, defaults, extract};
use projections_extractor_sdk::testing::{self, Process};
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The package the conventions below leave out.
const HAMCREST: &str = "package:org.hamcrest";

/// What `run` makes of the migration's later side, in a run `trusted` or not: the extraction, or its failure.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/junit5-migration/after")
        .canonicalize()
        .unwrap();
    let definition =
        json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite", "team": "platform"}});
    let process = Process {
        trusted,
        ..Process::new(&root)
    };
    let cx = process.context(&root, definition).with_files(repository_files(&root).unwrap());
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

fn of_kind<'e>(extraction: &'e Value, collection: &str, kind: &str) -> Vec<&'e Value> {
    extraction[collection]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == kind)
        .collect()
}

/// A team's convention: it owns every artifact, and leaves out Hamcrest.
const TEAMS: &str = r#"load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).after(openrewrite.DEPENDENCIES, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove("package:org.hamcrest")
        for artifact in context.entities(kind = "artifact"):
            context.value(artifact["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let graph = &mut database.graph;
        let mut removed = BTreeSet::from([HAMCREST.to_owned()]);
        loop {
            let contained: Vec<String> = graph
                .relationships
                .values()
                .filter(|r| r["kind"] == "contains" && r["from"].as_str().is_some_and(|from| removed.contains(from)))
                .filter_map(|r| r["to"].as_str().map(str::to_owned))
                .filter(|to| !removed.contains(to))
                .collect();
            if contained.is_empty() {
                break;
            }
            removed.extend(contained);
        }
        graph.entities.retain(|id, _| !removed.contains(id));
        graph.relationships.retain(|_, r| {
            let touches = |end: &str| r[end].as_str().is_some_and(|id| removed.contains(id));
            !touches("from") && !touches("to")
        });
        for entity in graph.entities.values_mut().filter(|entity| entity["kind"] == "artifact") {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let script = scripted(TEAMS).unwrap();
    let rust = run_on(true, |cx| {
        extract(cx, |options| defaults(options).after(STAGE_DEPENDENCIES, [teams()]))
    })
    .unwrap();
    let built_in = run_on(true, |cx| extract(cx, defaults)).unwrap();
    assert_eq!(script, rust);
    assert_eq!(
        of_kind(&script, "entities", "package").len() + 1,
        of_kind(&built_in, "entities", "package").len()
    );
    assert!(
        of_kind(&script, "entities", "artifact")
            .iter()
            .all(|artifact| artifact["data"]["team"] == "platform")
    );
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_tables_say() {
    // A relationship the dependencies stage draws later has an ID no entity a script adds takes.
    let failed = first(
        r#"load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).after(openrewrite.USES, stage("acme/note", note))

def note(context):
    context.add({"id": "depends-on:a:b", "kind": "note", "label": "note"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"depends-on:a:b\" is an ID"), "{}", failed.message);

    let failed = first(
        r#"load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).after(openrewrite.DEPENDENCIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    artifact = context.entities(kind = "artifact")[0]
    context.value(artifact["id"], "version", "0")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("is a value"), "{}", failed.message);

    // A project has no version, only the artifacts it depends on do, and a script can't give it one.
    let failed = first(
        r#"load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).after(openrewrite.DEPENDENCIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "project")[0]["id"], "version", "1.0.0")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"version\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_draws_types_with_the_uses_stage_its_own_way() {
    let extraction = scripted(
        r#"load("@projections/openrewrite", "openrewrite")

def pipeline(options, inputs):
    return openrewrite.defaults(options).replace(openrewrite.USES, openrewrite.uses(detail = "type", packages = ["org.junit"]))
"#,
    )
    .unwrap();
    assert!(!of_kind(&extraction, "entities", "type").is_empty(), "{extraction}");
    assert!(
        of_kind(&extraction, "entities", "package")
            .iter()
            .all(|package| package["id"].as_str().unwrap().starts_with("package:org.junit"))
    );
}

#[test]
fn a_version_that_starts_with_the_integer_mark_is_written_as_the_table_has_it() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("rewrite")).unwrap();
    let table = "projectName,sourceSet,groupId,artifactId,version,datedSnapshotVersion,scope,count\n\
                 Core,main,org.example,odd,\u{E000}1,\u{E000}1,compile,1\n";
    fs::write(root.path().join("rewrite/org.openrewrite.maven.table.DependenciesInUse.csv"), table).unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite"}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, projections_extractor_openrewrite_data_tables::collect).unwrap();
    let artifact = of_kind(&extraction, "entities", "artifact")[0];
    assert_eq!(artifact["data"]["version"], "\u{E000}1", "{artifact}");
}

#[test]
fn an_unplaced_project_that_starts_with_the_integer_mark_is_reported_as_the_table_names_it() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("rewrite")).unwrap();
    let table = "projectName,sourceSet,groupId,artifactId,version,datedSnapshotVersion,scope,count\n\
                 \u{E000}1,main,org.example,odd,1.0,1.0,compile,1\n";
    fs::write(root.path().join("rewrite/org.openrewrite.maven.table.DependenciesInUse.csv"), table).unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite"}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, projections_extractor_openrewrite_data_tables::collect).unwrap();
    assert_eq!(extraction["metadata"]["unplacedProjects"], json!(["\u{E000}1"]), "{extraction}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/openrewrite", "openrewrite")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return openrewrite.defaults(options).before(openrewrite.USES, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first(
        "load('@projections/openrewrite', 'openrewrite')\n\ndef pipeline(options, inputs):\n    return [openrewrite.uses(detail = 'method')]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.detail"), "{}", failed.message);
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
