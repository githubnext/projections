//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script may change of what the plan says,
//! and where its failures point.

use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use projections_extractor_terraform_plan::script::{Script, collect_script};
use projections_extractor_terraform_plan::{STAGE_GRAPH, Stage, defaults, extract};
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
    let mut inputs = json!({"planJsonPath": "aws/base.plan.json"});
    inputs["team"] = json!("platform");
    let definition = json!({"id": "dependencies", "extractor": "terraform-infrastructure", "inputs": inputs});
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
        .filter(|entity| entity["kind"] == "resource")
        .collect()
}

/// A team's convention: it owns every package, and leaves out the one whose ID sorts first.
const TEAMS: &str = r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove(sorted([package["id"] for package in context.entities(kind = "resource")])[0])
        for package in context.entities(kind = "resource"):
            context.value(package["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let first = database
            .entities
            .iter()
            .filter(|entity| entity["kind"] == "resource")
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
        for entity in database.entities.iter_mut().filter(|entity| entity["kind"] == "resource") {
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
fn a_script_adds_its_own_values_but_never_changes_what_the_plan_says() {
    let (extraction, _) = scripted(
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/first", first)).after("acme/first", stage("acme/second", second))

def first(context):
    for package in context.entities(kind = "resource"):
        context.value(package["id"], "reviewed", False)

def second(context):
    for package in context.entities(kind = "resource"):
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
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    package = [p for p in context.entities(kind = "resource") if "type" in p["data"]][0]
    context.value(package["id"], "type", "0")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("drew from"), "{}", failed.message);

    // A resource the plan leaves alone has no action, and a script can't give it one.
    let failed = first(
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/destroy", destroy))

def destroy(context):
    context.value("aws_ssm_parameter.database_url", "action", "delete")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"action\" is a value"), "{}", failed.message);

    // This plan imports nothing, so no resource has `importing`, and a script can't say Terraform plans an import.
    let failed = first(
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/import", adopt))

def adopt(context):
    context.value("aws_ssm_parameter.database_url", "importing", True)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"importing\" is a value"), "{}", failed.message);
}

#[test]
fn a_script_never_takes_an_address() {
    // An address this plan doesn't have may be one another plan does (one it destroys): a comparison would match the two.
    for (id, previous) in [
        ("aws_instance.ghost", "team:ghost"),
        ("team:ghost", "module.gone.aws_instance.ghost"),
    ] {
        let failed = first(&format!(
            r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/ghost", ghost))

def ghost(context):
    context.add({{"id": "{id}", "kind": "group", "label": "ghost", "previousIds": ["{previous}"]}})
"#
        ));
        assert_eq!(failed.line, Some(8), "{id}: {}", failed.message);
        assert!(failed.message.contains("is an ID"), "{id}: {}", failed.message);
    }
}

#[test]
fn a_script_reads_what_terraform_marks_sensitive_as_replaced() {
    let (extraction, _) = scripted(
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).after(plan.GRAPH, stage("acme/copy", copy))

def copy(context):
    password = context.entity("module.database.aws_db_instance.main")["data"]["values"]["password"]
    url = context.entity("aws_ssm_parameter.database_url")["data"]["values"]["value"]
    context.value("aws_ssm_parameter.database_url", "copied", password + " " + url)
"#,
    );
    let extraction = extraction.unwrap();
    let parameter = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == "aws_ssm_parameter.database_url")
        .unwrap();
    assert_eq!(parameter["data"]["copied"], "(sensitive value) (sensitive value)");
}

#[test]
fn a_value_that_starts_with_the_integer_mark_is_written_as_the_plan_has_it() {
    let root = tempfile::tempdir().unwrap();
    let plan = json!({
        "format_version": "1.2",
        "terraform_version": "1.14.0",
        "planned_values": {"root_module": {"resources": [{
            "address": "aws_s3_bucket.odd", "mode": "managed", "type": "aws_s3_bucket", "name": "odd",
            "provider_name": "registry.terraform.io/hashicorp/aws", "values": {"bucket": "\u{E000}123"}, "sensitive_values": {}
        }]}},
        "resource_changes": [{
            "address": "aws_s3_bucket.odd", "mode": "managed", "type": "aws_s3_bucket", "name": "odd",
            "provider_name": "registry.terraform.io/hashicorp/aws",
            "change": {"actions": ["create"], "before": null, "after": {"bucket": "\u{E000}123"}, "after_unknown": {}, "before_sensitive": false, "after_sensitive": {}}
        }]
    });
    fs::write(root.path().join("plan.json"), plan.to_string()).unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let process = Process::new(root.path());
    let cx = process.context(root.path(), definition).with_files(vec!["plan.json".to_owned()]);
    let extraction = cx
        .finish(projections_extractor_terraform_infrastructure::collect(&cx).unwrap())
        .unwrap();
    let bucket = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == "aws_s3_bucket.odd")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(bucket["data"]["values"]["bucket"], "\u{E000}123", "{bucket}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/plan", "plan")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return plan.defaults(options).before(plan.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first("load('@projections/plan', 'plan')\n\ndef pipeline(options, inputs):\n    return [plan.plan(path = '')]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.planJsonPath"), "{}", failed.message);
}

#[test]
fn a_script_runs_terraform_only_as_the_definition_s_inputs_say() {
    // The definition reads a saved plan, so the CLI checks no program and declares no network for it.
    let (result, _) = scripted(
        "load('@projections/plan', 'plan')\n\ndef pipeline(options, inputs):\n    return plan.defaults(options).replace(plan.PLAN, plan.plan(directory = '.'))\n",
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs terraform with options the definition's inputs don't name"),
        "{error}"
    );
    // Another saved plan runs nothing.
    let (result, _) = scripted(
        "load('@projections/plan', 'plan')\n\ndef pipeline(options, inputs):\n    return plan.defaults(options).replace(plan.PLAN, plan.plan(path = 'aws/head.plan.json'))\n",
    );
    let extraction = result.unwrap();
    assert!(!extraction["entities"].as_array().unwrap().is_empty(), "{extraction}");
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
