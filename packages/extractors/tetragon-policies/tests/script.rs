//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script reads and may change of what the
//! policies say, and where its failures point.

use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use projections_extractor_tetragon::script::{Script, collect_script};
use projections_extractor_tetragon::{STAGE_POLICIES, Stage, defaults, extract};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The cluster-wide policy, which covers every workload, the conventions below leave out.
const PROTECT_CREDENTIALS: &str = "policy:tetragon:TracingPolicy:protect-credentials";

/// What `run` makes of the deployment fixture, in a run `trusted` or not: the normalized extraction, or its failure,
/// and the warnings either way.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/deployment");
    let root = fixture.join("after");
    let mut inputs: Value = serde_json::from_str(&fs::read_to_string(fixture.join("inputs.json")).unwrap()).unwrap();
    inputs["team"] = json!("platform");
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": inputs});
    let process = Process {
        trusted,
        ..Process::new(&root)
    };
    let context = process.context(&root, definition).with_files(repository_files(&root).unwrap());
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

fn items<'e>(extraction: &'e Value, collection: &str, kind: &str) -> Vec<&'e Value> {
    extraction[collection]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == kind)
        .collect()
}

/// A team's convention: it owns every policy, and leaves out the one that protects credentials.
const TEAMS: &str = r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove("policy:tetragon:TracingPolicy:protect-credentials")
        for policy in context.entities(kind = "policy"):
            context.value(policy["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage: the policy it removes, it removes from what the later stages read too.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let model = &mut database.model;
        // The policy, the probes it declares and the selectors they filter by.
        let reached = |relationships: &[Value], kind: &str, from: &BTreeSet<String>| -> Vec<String> {
            relationships
                .iter()
                .filter(|r| r["kind"] == kind && r["from"].as_str().is_some_and(|id| from.contains(id)))
                .filter_map(|r| r["to"].as_str().map(str::to_owned))
                .collect()
        };
        let policy = BTreeSet::from([PROTECT_CREDENTIALS.to_owned()]);
        let probes: BTreeSet<String> = reached(&model.relationships, "declares", &policy).into_iter().collect();
        let mut removed = policy;
        removed.extend(reached(&model.relationships, "filters", &probes));
        removed.extend(probes);
        model
            .entities
            .retain(|entity| !entity["id"].as_str().is_some_and(|id| removed.contains(id)));
        model.relationships.retain(|r| {
            let touches = |end: &str| r[end].as_str().is_some_and(|id| removed.contains(id));
            !touches("from") && !touches("to")
        });
        model.identities.remove(PROTECT_CREDENTIALS);
        model.scopes.retain(|(policy, _)| policy != PROTECT_CREDENTIALS);
        model.resources.remove(PROTECT_CREDENTIALS);
        for entity in model.entities.iter_mut().filter(|entity| entity["kind"] == "policy") {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, _) = scripted(TEAMS);
    let (rust, _) = run_on(true, |cx| extract(cx, |options| defaults(options).after(STAGE_POLICIES, [teams()])));
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let (script, built_in) = (script.unwrap(), built_in.unwrap());
    assert_eq!(script, rust.unwrap());
    assert_eq!(
        items(&script, "entities", "policy").len() + 1,
        items(&built_in, "entities", "policy").len()
    );
    assert!(
        items(&script, "entities", "policy")
            .iter()
            .all(|policy| policy["data"]["team"] == "platform")
    );
    // The workloads stage after it relates no workload to the removed policy.
    let covers = |extraction: &Value| -> BTreeSet<String> {
        items(extraction, "relationships", "covers")
            .iter()
            .map(|r| r["from"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(covers(&built_in).contains(PROTECT_CREDENTIALS));
    assert!(!covers(&script).contains(PROTECT_CREDENTIALS));
    // Its probes and selectors went with it, and the hooks they attached to stay.
    let declared: BTreeSet<&str> = items(&built_in, "relationships", "declares")
        .iter()
        .filter(|r| r["from"] == PROTECT_CREDENTIALS)
        .filter_map(|r| r["to"].as_str())
        .collect();
    assert!(!declared.is_empty());
    assert!(
        items(&script, "entities", "probe")
            .iter()
            .all(|probe| !declared.contains(probe["id"].as_str().unwrap()))
    );
    assert_eq!(items(&script, "entities", "hook").len(), items(&built_in, "entities", "hook").len());
    assert_eq!(script["metadata"]["policies"], json!(3));
}

#[test]
fn a_stage_that_only_reads_leaves_the_extraction_as_the_built_in_draws_it() {
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let built_in = built_in.unwrap();
    for after in ["tetragon.CRDS", "tetragon.POLICIES", "tetragon.WORKLOADS"] {
        let (read, _) = scripted(&format!(
            r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after({after}, stage("acme/read", read))

def read(context):
    if {after} != tetragon.CRDS and (not context.entities(kind = "hook") or not context.entities(kind = "subject")):
        fail("no hooks or subjects")
"#
        ));
        assert_eq!(read.unwrap(), built_in, "after {after}");
    }
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_policies_say() {
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.AGENT, stage("acme/rewrite", rewrite))

def rewrite(context):
    policy = context.entities(kind = "policy")[0]
    context.value(policy["id"], "mode", "monitor")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("is a value"), "{}", failed.message);

    // The fixture's policies aren't templated, and a script can't say one is.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.AGENT, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "policy")[0]["id"], "templated", True)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"templated\" is a value"), "{}", failed.message);

    // Nor say what it doesn't model, under either spelling, though the fixture's policy has nothing unmodeled.
    for name in ["unmodeled", "unmodelled"] {
        let failed = first(&format!(
            r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.AGENT, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "policy")[0]["id"], "{name}", True)
"#
        ));
        assert_eq!(failed.line, Some(8), "{}", failed.message);
        assert!(failed.message.contains(&format!("\"{name}\" is a value")), "{}", failed.message);
    }
}

#[test]
fn what_a_later_built_in_stage_writes_is_the_built_in_s_too() {
    // A read-only stage after the policies, then one after the agent stage: the agent's settings are still its own.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/read", read))
    return pipeline.after(tetragon.AGENT, stage("acme/rewrite", rewrite))

def read(context):
    context.entities()

def rewrite(context):
    agent = context.entities(kind = "agent")[0]
    context.value(agent["id"], "policyFilter", True)
"#,
    );
    assert_eq!(failed.line, Some(13), "{}", failed.message);
    assert!(failed.message.contains("is a value"), "{}", failed.message);
    // Nor a relationship's that a later stage draws, such as the workloads' coverage.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/scratch", scratch))

def scratch(context):
    context.add({"id": "covers:a:b", "kind": "note", "label": "scratch"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"covers:a:b\" is an ID"), "{}", failed.message);
    // A script never takes an ID a later stage gives what it draws, such as the agent's, even before that stage runs.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/scratch", scratch))

def scratch(context):
    context.add({"id": "agent:tetragon", "kind": "note", "label": "scratch"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"agent:tetragon\" is an ID"), "{}", failed.message);
    // A probe field the policy may set, such as `ignore`, is never a script's, even when no probe sets it.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "probe")[0]["id"], "ignore", True)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"ignore\" is a value"), "{}", failed.message);
    // Findings, which the deployment stages add to, are never a script's, even on a policy that has none yet.
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/clear", clear))

def clear(context):
    policy = context.entities(kind = "policy")[0]
    context.value(policy["id"], "findings", None)
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("\"findings\""), "{}", failed.message);
    // A script's own value stays its own through the later stages.
    let extraction = scripted(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/first", first))
    return pipeline.after(tetragon.WORKLOADS, stage("acme/second", second))

def first(context):
    for policy in context.entities(kind = "policy"):
        context.value(policy["id"], "reviewed", False)

def second(context):
    for policy in context.entities(kind = "policy"):
        context.value(policy["id"], "reviewed", True)
"#,
    )
    .0
    .unwrap();
    assert!(
        items(&extraction, "entities", "policy")
            .iter()
            .all(|policy| policy["data"]["reviewed"] == true)
    );
}

#[test]
fn a_script_runs_helm_or_kustomize_only_as_the_definition_s_inputs_say() {
    let (result, _) = scripted(
        "load('@projections/tetragon', 'tetragon')\n\ndef pipeline(options, inputs):\n    return tetragon.defaults(options).replace(tetragon.SOURCES, tetragon.sources(helm = {'chart': 'charts/tetragon'}))\n",
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs helm or kustomize with options the definition's inputs don't name"),
        "{error}"
    );
    // Other files run nothing.
    let (result, _) = scripted(
        "load('@projections/tetragon', 'tetragon')\n\ndef pipeline(options, inputs):\n    return tetragon.defaults(options).replace(tetragon.SOURCES, tetragon.sources(paths = ['deploy/tetragon/block-modules.yaml']))\n",
    );
    assert_eq!(items(&result.unwrap(), "entities", "policy").len(), 1);
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).before(tetragon.POLICIES, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed =
        first("load('@projections/tetragon', 'tetragon')\n\ndef pipeline(options, inputs):\n    return [tetragon.agent(path = '')]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.agentValuesPath"), "{}", failed.message);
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
fn a_probe_removed_before_its_policy_takes_its_selectors_with_it() {
    // The built-in's: the policy's probes, and each probe's selectors.
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let built_in = built_in.unwrap();
    let edges = |kind: &str, from: &str| -> Vec<String> {
        items(&built_in, "relationships", kind)
            .into_iter()
            .filter(|r| r["from"] == from)
            .map(|r| r["to"].as_str().unwrap().to_owned())
            .collect()
    };
    let probe = edges("declares", PROTECT_CREDENTIALS).into_iter().next().expect("a probe");
    let selectors = edges("filters", &probe);
    assert!(!selectors.is_empty(), "{probe} filters by no selector");
    // One stage removes the probe, a later one the policy.
    let source = format!(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/probe", probe))
    return pipeline.after("acme/probe", stage("acme/policy", policy))

def probe(context):
    context.remove("{probe}")

def policy(context):
    context.remove("{PROTECT_CREDENTIALS}")
"#
    );
    let (extraction, _) = scripted(&source);
    let extraction = extraction.unwrap();
    let ids: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    for selector in &selectors {
        assert!(!ids.contains(&selector.as_str()), "{selector} outlived its probe");
    }
}

#[test]
fn a_removed_policy_takes_its_probes_selectors_and_what_they_contain_at_once() {
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let built_in = built_in.unwrap();
    let probe = items(&built_in, "relationships", "declares")
        .into_iter()
        .find(|r| r["from"] == PROTECT_CREDENTIALS)
        .map(|r| r["to"].as_str().unwrap().to_owned())
        .expect("a probe");
    // In one stage: a note the probe contains, then the policy removed, then what's left read.
    let source = format!(
        r#"load("@projections/tetragon", "tetragon")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return tetragon.defaults(options).after(tetragon.POLICIES, stage("acme/prune", prune))

def prune(context):
    context.add({{"id": "team:note", "kind": "note", "label": "note"}})
    context.relate("contains", "{probe}", "team:note")
    context.remove("{PROTECT_CREDENTIALS}")
    left = [e["id"] for e in context.entities()]
    for id in ["{probe}", "team:note"]:
        if id in left:
            fail(id + " outlived its policy")
    if [e for e in context.entities(kind = "selector") if e["id"].startswith("selector:tetragon:TracingPolicy:protect-credentials/")]:
        fail("a selector outlived its policy")
"#
    );
    let (extraction, _) = scripted(&source);
    let extraction = extraction.unwrap();
    let ids: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    assert!(!ids.contains(&"team:note"), "{ids:?}");
}
