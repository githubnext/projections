//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the lockfile says,
//! and where its failures point.

use projections_extractor_nuget::script::{Script, collect_script};
use projections_extractor_nuget::{STAGE_GRAPH, Stage, defaults, extract};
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
    let mut inputs = json!({"assetsPaths": ["nuget/project.assets.json"]});
    inputs["team"] = json!("platform");
    let definition = json!({"id": "dependencies", "extractor": "nuget-dependencies", "inputs": inputs});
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
const TEAMS: &str = r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/teams", teams(inputs["team"])))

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
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/first", first)).after("acme/first", stage("acme/second", second))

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
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    package = [p for p in context.entities(kind = "package") if "version" in p["data"]][0]
    context.value(package["id"], "version", "0")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("is a value"), "{}", failed.message);

    // A project has no version, only the packages it uses do, and a script can't give it one.
    let failed = first(
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "project")[0]["id"], "version", "1.0.0")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"version\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_never_takes_an_id_the_built_in_gives() {
    // Another revision may have this one, and a comparison would match what the script adds to it.
    let failed = first(
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/ghost", ghost))

def ghost(context):
    context.add({"id": "nuget-library:App.csproj:net8.0:ghost", "kind": "package", "label": "ghost"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(
        failed.message.contains("\"nuget-library:App.csproj:net8.0:ghost\" is an ID"),
        "{}",
        failed.message
    );
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).before(nuget.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first("load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    return [nuget.assets(paths = [])]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.assetsPaths"), "{}", failed.message);
}

#[test]
fn a_script_runs_dotnet_only_as_the_definition_s_inputs_say() {
    // The definition reads files, so the CLI checks no program and declares no network for it.
    let (result, _) = scripted(
        "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    return nuget.defaults(options).replace(nuget.ASSETS, nuget.assets(projects = ['App.csproj']))\n",
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs dotnet restore with options the definition's inputs don't name"),
        "{error}"
    );
    // Other assets files run nothing.
    let (result, _) = scripted(
        "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    return nuget.defaults(options).replace(nuget.ASSETS, nuget.assets(paths = ['missing.json']))\n",
    );
    // The script's path is the one read: the revision lacks it, so it's a missing input.
    let extraction = result.unwrap();
    assert_eq!(extraction["missingInputs"], serde_json::json!(["missing.json"]), "{extraction}");
}

#[test]
fn a_warning_at_an_entity_without_evidence_is_at_the_script_s_line() {
    let (result, warnings) = scripted(
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/check", check))

def check(context):
    package = context.entities()[0]
    context.warn("Check its license", at = package["id"])
"#,
    );
    result.unwrap();
    let warning = warnings.iter().find(|warning| warning.message == "Check its license").unwrap();
    assert_eq!(
        (warning.path.as_deref(), warning.line),
        (Some("extract.star"), Some(9)),
        "{warning:?}"
    );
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
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).replace(nuget.ASSETS, nuget.assets(paths = ['missing.json'])).after(nuget.GRAPH, stage("acme/add", add))

def add(context):
    context.add({"id": "team:platform", "kind": "team", "label": "platform"})
"#,
    );
    let extraction = result.unwrap();
    assert_eq!(extraction["presence"], "absent", "{extraction}");
    assert_eq!(extraction["entities"], serde_json::json!([]), "{extraction}");
}

#[test]
fn a_rooted_path_fails_at_the_factory_s_line() {
    let failed = first(
        "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    return [nuget.assets(paths = ['/tmp/project.assets.json'])]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.assetsPaths"), "{}", failed.message);
    // A path relative to the project may still leave it, into the repository.
    // The factory takes each, and the pipeline the script returns runs.
    let accepts = |path: &str| {
        let (result, _) = scripted(&format!(
            "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    nuget.assets(paths = ['{path}'])\n    return nuget.defaults(options)\n"
        ));
        result.unwrap_or_else(|error| panic!("{path}: {error:#}"));
    };
    accepts("../shared/project.assets.json");
    // A project to restore is relative to the project too: a rooted one fails at the factory's line, a relative one
    // that leaves it doesn't.
    let failed = first(
        "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    nuget.assets(projects = ['/tmp/App.csproj'])\n    return nuget.defaults(options)\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.projects"), "{}", failed.message);
    let (result, _) = scripted(
        "load('@projections/nuget', 'nuget')\n\ndef pipeline(options, inputs):\n    nuget.assets(projects = ['../Shared/App.csproj'])\n    return nuget.defaults(options)\n",
    );
    result.unwrap();
    // Off Windows, `:` and `\\` are a file name's own, as the SDK's paths read them.
    if !cfg!(windows) {
        accepts("a:cache/project.assets.json");
    }
}

#[test]
fn removing_a_project_removes_its_target_frameworks_and_what_they_resolve() {
    let (extraction, _) = scripted(
        r#"load("@projections/nuget", "nuget")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return nuget.defaults(options).after(nuget.GRAPH, stage("acme/drop", drop))

def drop(context):
    for project in context.entities(kind = "project"):
        context.remove(project["id"])
"#,
    );
    let extraction = extraction.unwrap();
    // The fixture's one project owns every target framework and library: none is left behind.
    assert_eq!(extraction["entities"], json!([]), "{extraction}");
    assert_eq!(extraction["relationships"], json!([]), "{extraction}");
}
