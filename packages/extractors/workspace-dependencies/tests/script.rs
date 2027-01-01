//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the lockfile says,
//! and where its failures point.

use projections_extractor_node_workspace::script::{Script, collect_script};
use projections_extractor_node_workspace::{STAGE_GRAPH, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// A copy of the committed fixtures, each `*.fixture` file under its real name.
fn fixtures() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if entry.file_type().unwrap().is_dir() {
                fs::create_dir_all(to.join(&name)).unwrap();
                copy(&entry.path(), &to.join(&name));
            } else {
                fs::copy(entry.path(), to.join(name.strip_suffix(".fixture").unwrap_or(&name))).unwrap();
            }
        }
    }
    let copied = tempfile::tempdir().unwrap();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"), copied.path());
    copied
}

/// What `run` makes of the fixture project, in a run `trusted` or not: the normalized extraction, or its failure, and
/// the warnings either way.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let root = fixtures();
    let mut inputs = json!({"root": "npm"});
    inputs["team"] = json!("platform");
    let definition = json!({"id": "dependencies", "extractor": "workspace-dependencies", "inputs": inputs});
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

fn packages(extraction: &Value) -> Vec<&Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "package")
        .collect()
}

/// A team's convention: it owns every package, and leaves out the one whose ID sorts first.
const TEAMS: &str = r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove(sorted([package["id"] for package in context.entities(kind = "package")])[0])
        for package in context.entities(kind = "package"):
            context.value(package["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let first = database
            .entities
            .iter()
            .filter(|entity| entity["kind"] == "package")
            .filter_map(|entity| entity["id"].as_str())
            .min()
            .unwrap()
            .to_owned();
        let mut removed = BTreeSet::from([first]);
        loop {
            let contained: Vec<String> = database
                .relationships
                .iter()
                .filter(|r| r["kind"] == "contains" && r["from"].as_str().is_some_and(|from| removed.contains(from)))
                .filter_map(|r| r["to"].as_str().map(str::to_owned))
                .filter(|to| !removed.contains(to))
                .collect();
            if contained.is_empty() {
                break;
            }
            removed.extend(contained);
        }
        database
            .entities
            .retain(|entity| !entity["id"].as_str().is_some_and(|id| removed.contains(id)));
        database.relationships.retain(|r| {
            let touches = |end: &str| r[end].as_str().is_some_and(|id| removed.contains(id));
            !touches("from") && !touches("to")
        });
        for entity in database.entities.iter_mut().filter(|entity| entity["kind"] == "package") {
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
    assert_eq!(packages(&script).len() + 1, packages(&built_in).len());
    assert!(packages(&script).iter().all(|package| package["data"]["team"] == "platform"));
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_lockfile_says() {
    let (extraction, _) = scripted(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/first", first)).after("acme/first", stage("acme/second", second))

def first(context):
    for package in context.entities(kind = "package"):
        context.value(package["id"], "reviewed", False)

def second(context):
    for package in context.entities(kind = "package"):
        context.value(package["id"], "reviewed", True)
    if not context.relationships():
        fail("no relationships")
"#,
    );
    assert!(
        packages(&extraction.unwrap())
            .iter()
            .all(|package| package["data"]["reviewed"] == true)
    );

    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    # A version the lockfile resolves, not one a workspace member's package.json declares.
    package = [p for p in context.entities(kind = "external-package") if "version" in p["data"]][0]
    context.value(package["id"], "version", "0")
"#,
    );
    assert_eq!(failed.line, Some(10), "{}", failed.message);
    assert!(failed.message.contains("\"version\" is a value"), "{}", failed.message);

    // Only a workspace member has a path in the repository, and a script can't give an installed package one.
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "external-package")[0]["id"], "path", "vendor/left-pad")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"path\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_never_takes_an_id_the_built_in_gives() {
    // Another revision may have this one, and a comparison would match what the script adds to it.
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/ghost", ghost))

def ghost(context):
    context.add({"id": "package:ghost", "kind": "external-package", "label": "ghost"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"package:ghost\" is an ID"), "{}", failed.message);
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).before(workspace.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first(
        "load('@projections/workspace', 'workspace')\n\ndef pipeline(options, inputs):\n    return [workspace.workspace(root = '')]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.root"), "{}", failed.message);

    let failed = first(
        "load('@projections/workspace', 'workspace')\n\ndef pipeline(options, inputs):\n    return [workspace.workspace(package_manager = 'deno')]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("npm, pnpm, yarn and bun"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: "fail('never runs')\n".to_owned(),
    };
    let (result, _) = run_on(false, |cx| collect_script(cx, &script));
    let error = result.unwrap_err();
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
    let (extraction, _) = scripted(block);
    extraction.unwrap();
}

#[test]
fn a_stage_after_the_graph_skips_a_revision_without_the_subject() {
    let (result, _) = scripted(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).replace(workspace.WORKSPACE, workspace.workspace(root = 'nowhere')).after(workspace.GRAPH, stage("acme/add", add))

def add(context):
    # Every revision with the workspace has a package, so this fails only where it ran on one without.
    context.value(context.entities(kind = "package")[0]["id"], "team", "platform")
"#,
    );
    let extraction = result.unwrap();
    assert_eq!(extraction["presence"], "absent", "{extraction}");
    assert_eq!(extraction["entities"], serde_json::json!([]), "{extraction}");
}

#[test]
fn a_removed_package_s_id_stays_the_built_in_s_and_a_script_s_own_entity_takes_a_version() {
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/replace", replace))

def replace(context):
    package = context.entities(kind = "external-package")[0]
    context.remove(package["id"])
    context.add({"id": package["id"], "kind": "external-package", "label": package["label"]})
"#,
    );
    assert_eq!(failed.line, Some(10), "{}", failed.message);
    assert!(failed.message.contains("gives what it draws"), "{}", failed.message);
    let (extraction, _) = scripted(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/release", release))

def release(context):
    context.add({"id": "release:next", "kind": "release", "label": "next"})
    context.value("release:next", "version", "2.0.0")
"#,
    );
    let extraction = extraction.unwrap();
    let release = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "release:next")
        .unwrap();
    assert_eq!(release["data"]["version"], "2.0.0");
}

#[test]
fn a_script_can_t_make_a_dependency_a_member_or_a_replacement_the_original() {
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/member", member))

def member(context):
    context.value(context.entities(kind = "external-package")[0]["id"], "workspaceMember", True)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"workspaceMember\" is a value"), "{}", failed.message);
    let failed = first(
        r#"load("@projections/workspace", "workspace")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return workspace.defaults(options).after(workspace.GRAPH, stage("acme/replace", replace))

def replace(context):
    package = context.entities(kind = "external-package")[0]
    context.remove(package["id"])
    context.add({"id": "acme:fork", "kind": "external-package", "label": "fork", "previousIds": [package["id"]]})
"#,
    );
    assert_eq!(failed.line, Some(10), "{}", failed.message);
    assert!(failed.message.contains("no previous ID"), "{}", failed.message);
}
