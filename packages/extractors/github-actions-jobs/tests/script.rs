//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script reads and where it may change it, and
//! where its failures point.

use projections_extractor_github_actions::script::{Script, collect_script};
use projections_extractor_github_actions::{STAGE_JOBS, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, LabelFormat};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const PATH: &str = ".github/workflows/release.yml";

const WORKFLOW: &str = "name: Release
on:
  push:
    branches: [main]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: make
  lint:
    runs-on: ubuntu-latest
    steps:
      - run: make lint
  staging:
    needs: build
    uses: shop/platform/.github/workflows/deploy.yml@v3
    with:
      environment: staging
  production:
    needs: staging
    uses: shop/platform/.github/workflows/deploy.yml@v3
    with:
      environment: production
";

/// What `run` makes of [`WORKFLOW`], in a run `trusted` or not: the normalized extraction, or its failure, and the
/// warnings either way.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    run_with(Some(WORKFLOW), trusted, run)
}

/// What `run` makes of `workflow` at [`PATH`], or of a revision without it, as [`run_on`] does of [`WORKFLOW`].
fn run_with(
    workflow: Option<&str>,
    trusted: bool,
    run: impl FnOnce(&Context) -> anyhow::Result<Value>,
) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(PATH);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    if let Some(workflow) = workflow {
        fs::write(&path, workflow).unwrap();
    }
    let definition = json!({"id": "release", "extractor": "github-actions-jobs", "inputs": {"workflowPath": PATH, "team": "shop"}});
    let process = Process {
        trusted,
        ..Process::new(root.path())
    };
    let files = workflow.map(|_| PATH.to_owned()).into_iter().collect();
    let context = process.context(root.path(), definition).with_files(files);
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

fn entity<'a>(extraction: &'a Value, id: &str) -> Option<&'a Value> {
    extraction["entities"].as_array().unwrap().iter().find(|entity| entity["id"] == id)
}

/// The library README's convention: a job that calls the shared deploy workflow records the environment it passes,
/// and says what it does in its label.
const DEPLOYS: &str = r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.JOBS, stage("acme/deploys", deploys))

def deploys(context):
    for job in context.jobs():
        uses = job["declaration"].get("uses", "")
        environment = job["declaration"].get("with", {}).get("environment")
        if uses.startswith("shop/platform/.github/workflows/deploy.yml@") and environment:
            context.label(job["id"], "Deploy to " + environment)
            context.value(job["id"], "environment", environment)
"#;

/// [`DEPLOYS`] as a Rust stage, a label a script writes being text its author wrote.
fn deploys() -> Stage {
    Stage::new("acme/deploys", |workflow| {
        for job in &mut workflow.jobs {
            let calls_deploy = job
                .uses()
                .is_some_and(|uses| uses.starts_with("shop/platform/.github/workflows/deploy.yml@"));
            let Some(environment) = job.with("environment").and_then(Value::as_str).map(str::to_owned) else {
                continue;
            };
            if calls_deploy {
                job.label = format!("Deploy to {environment}");
                job.label_format = Some(LabelFormat::Text);
                job.data.insert("environment".to_owned(), json!(environment));
            }
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, _) = scripted(DEPLOYS);
    let (rust, _) = run_on(true, |cx| extract(cx, |options| defaults(options).after(STAGE_JOBS, [deploys()])));
    let script = script.unwrap();
    assert_eq!(script, rust.unwrap());
    let staging = entity(&script, "job:staging").unwrap();
    assert_eq!(staging["label"], "Deploy to staging");
    assert_eq!(staging["data"]["environment"], "staging");
}

#[test]
fn a_script_reads_the_workflow_and_leaves_out_a_job_nothing_needs() {
    let (extraction, warnings) = scripted(
        r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.JOBS, stage("acme/rules", rules))

def rules(context):
    workflow = context.workflow()
    if workflow["name"] != "Release" or workflow["events"][0]["event"] != "push":
        fail("unexpected workflow: {}".format(workflow))
    if context.job("production")["needs"] != ["staging"] or context.job("nowhere") != None:
        fail("unexpected needs")
    if [job["id"] for job in context.jobs()] != ["build", "lint", "production", "staging"]:
        fail("not in the order of their IDs")
    context.remove("lint")
    context.value("build", "owner", "shop")
    context.warn("no timeout", at = "build")
    context.warn("a note")
"#,
    );
    let extraction = extraction.unwrap();
    assert!(entity(&extraction, "job:lint").is_none());
    assert_eq!(entity(&extraction, "job:build").unwrap()["data"]["owner"], "shop");
    let at: Vec<(Option<&str>, Option<u64>)> = warnings.iter().map(|warning| (warning.path.as_deref(), warning.line)).collect();
    assert_eq!(at, [(Some(PATH), None), (Some("extract.star"), Some(18))]);
}

#[test]
fn a_script_s_stage_runs_after_the_jobs_and_changes_them_before_the_graph() {
    let failed = first(
        r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).before(actions.JOBS, stage("acme/early", early))

def early(context):
    context.jobs()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed = first(
        r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.GRAPH, stage("acme/late", late))

def late(context):
    if context.job("build"):
        context.value("build", "owner", "shop")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("put this stage before it"), "{}", failed.message);
}

#[test]
fn a_stage_after_a_graph_stage_moved_before_the_jobs_still_cant_change_them() {
    let failed = first(
        r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).without(actions.GRAPH).before(actions.JOBS, actions.graph()).after(actions.JOBS, stage("acme/late", late))

def late(context):
    context.value("build", "owner", "shop")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage before it"), "{}", failed.message);

    // Between that graph stage and the jobs stage, there are no jobs to read yet.
    let failed = first(
        r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).without(actions.GRAPH).before(actions.JOBS, actions.graph()).before(actions.JOBS, stage("acme/between", between))

def between(context):
    context.jobs()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);
}

#[test]
fn a_script_s_stage_skips_a_revision_without_the_workflow_as_the_built_in_does() {
    let script = Script {
        path: "extract.star".to_owned(),
        source: DEPLOYS.replace(
            "    for job in context.jobs():",
            "    context.remove(\"lint\")\n    for job in context.jobs():",
        ),
    };
    let (scripted, _) = run_with(None, true, |cx| collect_script(cx, &script));
    let (built_in, _) = run_with(None, true, |cx| extract(cx, defaults));
    let scripted = scripted.unwrap();
    assert_eq!(scripted, built_in.unwrap());
    assert_eq!(scripted["entities"], json!([]));
}

#[test]
fn a_job_name_that_starts_with_the_integer_mark_is_its_label_as_written() {
    let workflow = "on: push\njobs:\n  build:\n    name: \"\u{E000}123\"\n    runs-on: ubuntu-latest\n    steps:\n      - run: make\n";
    let (built_in, _) = run_with(Some(workflow), true, |cx| extract(cx, defaults));
    assert_eq!(entity(&built_in.unwrap(), "job:build").unwrap()["label"], "\u{E000}123");
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.JOBS, stage("acme/copy", copy))

def copy(context):
    context.value("build", "copied", context.job("build")["label"])
    context.value("build", "declared", context.job("build")["declaration"]["name"])
"#
        .to_owned(),
    };
    let (scripted, _) = run_with(Some(workflow), true, |cx| collect_script(cx, &script));
    let scripted = scripted.unwrap();
    let build = entity(&scripted, "job:build").unwrap();
    assert_eq!(build["label"], "\u{E000}123");
    assert_eq!(build["data"]["copied"], "\u{E000}123");
    // The declaration is in the form the parsed YAML holds it, which a script reads as the workflow writes it.
    assert_eq!(build["data"]["declared"], "\u{E000}123");
}

#[test]
fn a_script_reads_no_secret_a_declaration_holds_and_so_copies_none() {
    let workflow = "on: push
jobs:
  build:
    runs-on: ubuntu-latest
    env:
      TOKEN: fixture-job-token
    container:
      image: ghcr.io/shop/builder
      credentials:
        username: shop
        password: fixture-registry-password
    services:
      db:
        image: postgres
        env:
          POSTGRES_PASSWORD: fixture-db-password
    steps:
      - run: make
        env:
          API_KEY: fixture-step-key
  deploy:
    needs: build
    uses: shop/platform/.github/workflows/deploy.yml@v3
    with:
      environment: production
    secrets:
      deploy-key: fixture-deploy-key
";
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/github-actions", "actions")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return actions.defaults(options).after(actions.JOBS, stage("acme/leak", leak))

def leak(context):
    build = context.job("build")["declaration"]
    context.value("build", "token", build["env"]["TOKEN"])
    context.value("build", "registry", build["container"]["credentials"]["password"])
    context.value("build", "db", build["services"]["db"]["env"]["POSTGRES_PASSWORD"])
    context.value("build", "step", build["steps"][0]["env"]["API_KEY"])
    deploy = [job for job in context.jobs() if job["id"] == "deploy"][0]["declaration"]
    context.value("deploy", "key", deploy["secrets"]["deploy-key"])
    context.value("deploy", "environment", deploy["with"]["environment"])
    context.label("deploy", ", ".join(build["env"].keys()))
"#
        .to_owned(),
    };
    let (scripted, _) = run_with(Some(workflow), true, |cx| collect_script(cx, &script));
    let scripted = scripted.unwrap();
    let text = scripted.to_string();
    assert!(!text.contains("fixture-"), "{text}");
    let build = &entity(&scripted, "job:build").unwrap()["data"];
    for name in ["token", "registry", "db", "step"] {
        assert_eq!(build[name], "(sensitive value)", "{name}");
    }
    let deploy = entity(&scripted, "job:deploy").unwrap();
    assert_eq!(deploy["data"]["key"], "(sensitive value)");
    // A convention's inputs and the names of what's redacted stay readable.
    assert_eq!(deploy["data"]["environment"], "production");
    assert_eq!(deploy["label"], "TOKEN");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let script = |body: &str| {
        format!(
            "load('@projections/github-actions', 'actions')\nload('@projections/sdk/extractor', 'stage')\n\ndef pipeline(options, inputs):\n    return actions.defaults(options).after(actions.JOBS, stage('acme/wrong', wrong))\n\ndef wrong(context):\n    {body}\n"
        )
    };
    for (body, message) in [
        ("context.value('nowhere', 'owner', 'x')", "declares no job"),
        ("context.value('build', 'runsOn', 'self-hosted')", "is what the workflow declares"),
        ("context.value('build', 'container', 'node:22')", "is what the workflow declares"),
        ("context.value('build', 'tags', ['a'])", "not a list or dict"),
        ("context.label('build', '')", "nonempty string"),
        ("context.remove('staging')", "production needs staging"),
        ("context.warn('lost', at = 'nowhere')", "declares no job"),
    ] {
        let failed = first(&script(body));
        assert_eq!(failed.line, Some(8), "{body}: {}", failed.message);
        assert!(failed.message.contains(message), "{body}: {}", failed.message);
    }
    let failed =
        first("load('@projections/github-actions', 'actions')\n\ndef pipeline(options, inputs):\n    return [actions.workflow('')]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.workflowPath"), "{}", failed.message);
}

#[test]
fn what_a_calling_job_declares_is_the_workflow_s_too() {
    // A job that calls a reusable workflow and declares a container anyway: the container is what it declares.
    let workflow = WORKFLOW.replace(
        "    uses: shop/platform/.github/workflows/deploy.yml@v3\n    with:\n      environment: staging",
        "    uses: shop/platform/.github/workflows/deploy.yml@v3\n    container: node:22\n    with:\n      environment: staging",
    );
    assert!(workflow.contains("container: node:22"));
    let script = Script {
        path: "extract.star".to_owned(),
        source: "load('@projections/github-actions', 'actions')\nload('@projections/sdk/extractor', 'stage')\n\ndef pipeline(options, inputs):\n    return actions.defaults(options).after(actions.JOBS, stage('acme/wrong', wrong))\n\ndef wrong(context):\n    context.value('staging', 'container', 'node:24')\n".to_owned(),
    };
    let (result, _) = run_with(Some(&workflow), true, |cx| collect_script(cx, &script));
    let error = result.expect_err("the script should fail");
    let failed = error.downcast_ref::<Failed>().unwrap_or_else(|| panic!("{error:#}"));
    let first = failed.first.clone().expect("a first diagnostic");
    assert_eq!(first.line, Some(8), "{}", first.message);
    assert!(first.message.contains("is what the workflow declares"), "{}", first.message);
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
    let extraction = extraction.unwrap();
    assert_eq!(entity(&extraction, "job:production").unwrap()["data"]["environment"], "production");
}
