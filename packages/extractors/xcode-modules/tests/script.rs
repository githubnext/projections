//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the projects and
//! pins say, and where its failures point.

use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files, testing};
use projections_extractor_xcode_project::script::{Script, collect_script};
use projections_extractor_xcode_project::{STAGE_GRAPH, Stage, defaults, extract};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// The package the conventions below leave out.
const LOG: &str = "swiftpm:package:swift-log";

fn harbor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/harbor-app")
}

/// What `run` makes of the project at `root`, in a run `trusted` or not: the extraction, or its failure.
fn run_at(root: &Path, trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    let root = root.canonicalize().unwrap();
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": {"team": "platform"}});
    let process = Process {
        trusted,
        ..Process::new(&root)
    };
    let cx = process.context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, run)
}

/// The extraction `source`, a script named `extract.star`, composes of the Harbor app, in a trusted run.
fn scripted(source: &str) -> anyhow::Result<Value> {
    scripted_at(&harbor(), source)
}

/// The extraction `source` composes of the project at `root`, in a trusted run.
fn scripted_at(root: &Path, source: &str) -> anyhow::Result<Value> {
    let script = Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    };
    run_at(root, true, |cx| collect_script(cx, &script))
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

/// A team's convention: it owns every target, and leaves out swift-log.
const TEAMS: &str = r#"load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).after(xcode.GRAPH, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove("swiftpm:package:swift-log")
        for target in context.entities(kind = "target"):
            context.value(target["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |xcode| {
        let graph = &mut xcode.graph;
        graph.entities.retain(|entity| entity["id"] != LOG);
        graph.relationships.retain(|r| r["from"] != LOG && r["to"] != LOG);
        for entity in graph.entities.iter_mut().filter(|entity| entity["kind"] == "target") {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let script = scripted(TEAMS).unwrap();
    let rust = run_at(&harbor(), true, |cx| {
        extract(cx, |options| defaults(options).after(STAGE_GRAPH, [teams()]))
    })
    .unwrap();
    let built_in = run_at(&harbor(), true, |cx| extract(cx, defaults)).unwrap();
    assert_eq!(script, rust);
    assert_eq!(
        of_kind(&script, "external-package").len() + 1,
        of_kind(&built_in, "external-package").len()
    );
    assert!(of_kind(&script, "target").iter().all(|target| target["data"]["team"] == "platform"));
}

#[test]
fn a_script_never_takes_a_relationship_s_id() {
    // Neither as its own ID nor as a previous one, which the Engine would reject, nor one another revision has.
    for body in [
        "context.add({'id': 'team:x', 'kind': 'group', 'label': 'x', 'previousIds': [context.relationships()[0]['id']]})",
        "context.add({'id': 'imports:a:b', 'kind': 'group', 'label': 'x'})",
    ] {
        let failed = first(&format!(
            "load('@projections/xcode', 'xcode')\nload('@projections/sdk/extractor', 'stage')\n\ndef pipeline(options, inputs):\n    return xcode.defaults(options).after(xcode.GRAPH, stage('acme/claim', claim))\n\ndef claim(context):\n    {body}\n"
        ));
        assert_eq!(failed.line, Some(8), "{body}: {}", failed.message);
        assert!(failed.message.contains("is an ID"), "{body}: {}", failed.message);
    }
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_pins_say() {
    // Telemetry is a local package, which no pin pins: a script can't make it look resolved.
    let failed = first(
        r#"load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).after(xcode.GRAPH, stage("acme/pin", pin))

def pin(context):
    context.value("swiftpm:package:telemetry", "version", "1.0.0")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"version\" is a value"), "{}", failed.message);

    // Only a package has a location, and a script can't give a target one.
    let failed = first(
        r#"load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).after(xcode.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "target")[0]["id"], "location", "https://example.test/kit.git")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"location\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_reads_another_configuration_with_the_targets_stage() {
    let extraction = scripted(
        r#"load("@projections/xcode", "xcode")

def pipeline(options, inputs):
    return xcode.defaults(options).replace(xcode.TARGETS, xcode.targets(configuration = "Release"))
"#,
    )
    .unwrap();
    assert!(
        of_kind(&extraction, "target")
            .iter()
            .all(|target| target["data"]["configuration"] == "Release")
    );
}

#[test]
fn a_version_that_starts_with_the_integer_mark_is_written_as_the_pins_have_it() {
    let root = tempfile::tempdir().unwrap();
    copy(&harbor(), root.path());
    let resolved = root
        .path()
        .join("Harbor.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved");
    let text = fs::read_to_string(&resolved).unwrap().replace("\"1.7.6\"", "\"\\ue0001\"");
    fs::write(&resolved, text).unwrap();
    let extraction = run_at(root.path(), false, projections_extractor_xcode_modules::collect).unwrap();
    let collections = of_kind(&extraction, "external-package")
        .into_iter()
        .find(|package| package["id"] == "swiftpm:package:swift-collections")
        .unwrap();
    assert_eq!(collections["data"]["version"], "\u{E000}1", "{collections}");
}

#[test]
fn a_stage_after_the_graph_skips_a_revision_without_a_project() {
    let root = tempfile::tempdir().unwrap();
    let extraction = scripted_at(
        root.path(),
        r#"load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).after(xcode.GRAPH, stage("acme/add", add))

def add(context):
    context.value(context.entities(kind = "target")[0]["id"], "team", "platform")
"#,
    )
    .unwrap();
    assert_eq!(extraction["presence"], "absent", "{extraction}");
    assert_eq!(extraction["entities"], json!([]));
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/xcode", "xcode")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return xcode.defaults(options).before(xcode.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first("load('@projections/xcode', 'xcode')\n\ndef pipeline(options, inputs):\n    return [xcode.projects(paths = [])]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.projects"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: "fail('never runs')\n".to_owned(),
    };
    let error = run_at(&harbor(), false, |cx| collect_script(cx, &script)).unwrap_err();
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

fn copy(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &destination.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
    }
}
