//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script reads and may change of what the
//! workflows say, and where its failures point.

use projections_extractor_agentic_workflows::script::{Script, collect_script};
use projections_extractor_agentic_workflows::{STAGE_GRAPH, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// What `run` makes of the docs-bot fixture, in a run `trusted` or not: the normalized extraction, or its failure,
/// and the warnings either way.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/docs-bot");
    let root = fixture.join("after");
    let mut inputs: Value = serde_json::from_str(&fs::read_to_string(fixture.join("inputs.json")).unwrap()).unwrap();
    inputs["team"] = json!("platform");
    let definition = json!({"id": "agentic-workflows", "extractor": "github-agentic-workflows", "inputs": inputs});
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

/// The workflow the conventions below leave out.
const TRIAGE: &str = "workflow:.github/workflows/issue-triage.md";

/// A team's convention: it owns every workflow, and leaves out issue triage.
const TEAMS: &str = r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        context.remove("workflow:.github/workflows/issue-triage.md")
        for workflow in context.entities(kind = "workflow"):
            context.value(workflow["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage.
fn teams() -> Stage {
    Stage::new("acme/teams", |workflows| {
        workflows.entities.retain(|entity| entity["id"] != TRIAGE);
        // The extraction counts the workflows it draws.
        workflows
            .workflows
            .retain(|workflow| format!("workflow:{}", workflow.path) != TRIAGE);
        workflows.relationships.retain(|r| r["from"] != TRIAGE && r["to"] != TRIAGE);
        for entity in workflows.entities.iter_mut().filter(|entity| entity["kind"] == "workflow") {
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
    assert_eq!(
        items(&script, "entities", "workflow").len() + 1,
        items(&built_in, "entities", "workflow").len()
    );
    assert!(
        items(&script, "entities", "workflow")
            .iter()
            .all(|workflow| workflow["data"]["team"] == "platform")
    );
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_workflows_say() {
    let failed = first(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    workflow = context.entities(kind = "workflow")[0]
    context.value(workflow["id"], "strict", False)
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("is a value"), "{}", failed.message);

    // A group isn't a workflow and has no strict mode, and a script can't give it one.
    let failed = first(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value(context.entities(kind = "group")[0]["id"], "strict", True)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"strict\" is a value"), "{}", failed.message);
}

#[test]
fn what_a_script_removes_leaves_the_groups_and_the_count() {
    let removed = |condition: &str| {
        scripted(&format!(
            r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/remove", remove))

def remove(context):
    for workflow in context.entities(kind = "workflow"):
        if {condition}:
            context.remove(workflow["id"])
"#
        ))
        .0
        .unwrap()
    };
    let one = removed(r#"workflow["id"] == "workflow:.github/workflows/docs-bot-links.md""#);
    let group = &items(&one, "entities", "group")[0];
    let listed = group["data"]["workflows"].as_array().unwrap();
    assert!(!listed.contains(&json!("docs-bot-links")), "{group}");
    assert_eq!(listed.len(), 3, "{group}");
    assert_eq!(one["metadata"]["workflows"], json!(4));
    let none = removed("True");
    assert_eq!(items(&none, "entities", "group")[0]["data"]["workflows"], json!([]));
    assert_eq!(none["metadata"]["workflows"], json!(0));
    assert_eq!(none["metadata"]["compilers"], json!([]));
    // What a script sets on a group stays through the later stages.
    let (annotated, _) = scripted(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = agentic.defaults(options).after(agentic.GRAPH, stage("acme/owner", owner))
    return pipeline.after("acme/owner", stage("acme/read", read))

def owner(context):
    context.value("group:docs-bot", "owner", "docs")

def read(context):
    if context.entity("group:docs-bot")["data"]["owner"] != "docs":
        fail("lost")
"#,
    );
    let annotated = annotated.unwrap();
    let group = &items(&annotated, "entities", "group")[0];
    assert_eq!(group["data"]["owner"], "docs", "{group}");
    assert_eq!(group["data"]["workflows"].as_array().unwrap().len(), 4, "{group}");
    // A group a script adds is its own: a later stage leaves the members it gave it.
    let (own, _) = scripted(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = agentic.defaults(options).after(agentic.GRAPH, stage("acme/group", group))
    return pipeline.after("acme/group", stage("acme/noop", noop))

def group(context):
    context.add({"id": "acme:external", "kind": "group", "label": "external", "data": {"workflows": ["external"]}})

def noop(context):
    pass
"#,
    );
    let own = own.unwrap();
    let added = own["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "acme:external")
        .unwrap();
    assert_eq!(added["data"]["workflows"], json!(["external"]), "{added}");
}

#[test]
fn a_script_groups_the_workflows_its_own_way() {
    let (extraction, _) = scripted(
        r#"load("@projections/agentic", "agentic")

def pipeline(options, inputs):
    return agentic.defaults(options).replace(agentic.GROUPS, agentic.groups(groups = {"triage": [".github/workflows/issue-*.md"]}))
"#,
    );
    let extraction = extraction.unwrap();
    let groups: Vec<&str> = items(&extraction, "entities", "group")
        .iter()
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    assert_eq!(groups, ["group:triage"]);
}

#[test]
fn a_group_named_with_the_integer_mark_is_a_string_to_a_later_stage() {
    // A stage after the graph reads each workflow's group as the string the factory was given, never as a number.
    let (extraction, _) = scripted(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = agentic.defaults(options).replace(agentic.GROUPS, agentic.groups(groups = {"\uE0001": ["*"]}))
    return pipeline.after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    for workflow in context.entities(kind = "workflow"):
        if workflow["data"].get("group") != "\uE0001":
            fail("group is %r" % workflow["data"].get("group"))
"#,
    );
    extraction.unwrap();
}

#[test]
fn a_class_named_with_the_integer_mark_is_a_string_to_a_later_stage() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(workflows.join("shared")).unwrap();
    fs::write(workflows.join("shared/tools.md"), "---\ntools:\n  github:\n---\nShared.\n").unwrap();
    fs::write(
        workflows.join("triage.md"),
        "---\non: issues\nimports:\n  - shared/tools.md\nskills:\n  - acme/skills/review@v1\n---\nTriage.\n",
    )
    .unwrap();
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    classes = {"\uE0001": ["**"]}
    pipeline = agentic.defaults(options).replace(agentic.WORKFLOWS, agentic.workflows(classes = classes))
    pipeline = pipeline.replace(agentic.CAPABILITIES, agentic.capabilities(classes = classes))
    return pipeline.after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    workflow = [w for w in context.entities(kind = "workflow") if w["data"]["path"].endswith("triage.md")][0]
    for field in ["imports", "skills"]:
        if not workflow["data"][field]:
            fail("no " + field)
        for item in workflow["data"][field]:
            if item["classes"] != ["\uE0001"]:
                fail("%s classes are %r" % (field, item["classes"]))
"#
        .to_owned(),
    };
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process {
        trusted: true,
        ..Process::new(root.path())
    };
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    collect_script(&cx, &script).unwrap();
}

#[test]
fn a_lock_s_compiler_version_that_starts_with_the_integer_mark_is_written_as_its_header_has_it() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(workflows.join("odd.md"), "---\non: issues\n---\nTriage.\n").unwrap();
    let header = json!({"compiler_version": "\u{E000}1"});
    fs::write(workflows.join("odd.lock.yml"), format!("# gh-aw-metadata: {header}\nname: odd\n")).unwrap();
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process::new(root.path());
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    let extraction = cx
        .finish(projections_extractor_github_agentic_workflows::collect(&cx).unwrap())
        .unwrap();
    let workflow = items(&extraction, "entities", "workflow")[0];
    assert_eq!(workflow["data"]["lock"]["compiler"], "\u{E000}1", "{workflow}");
    assert_eq!(extraction["metadata"]["compilers"], json!(["\u{E000}1"]), "{extraction}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).before(agentic.GRAPH, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    let failed =
        first("load('@projections/agentic', 'agentic')\n\ndef pipeline(options, inputs):\n    return [agentic.files(paths = [])]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.paths"), "{}", failed.message);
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
fn a_finding_s_parsed_facts_are_written_as_a_stage_gave_them() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(workflows.join("triage.md"), "---\non: issues\n---\nTriage.\n").unwrap();
    // A team's stage: facts in the form `numbers::parse` gives, as read from front matter.
    let audit = Stage::new("acme/audit", |agentic| {
        let facts = projections_extractor_sdk::numbers::parse(r#"{"downloads": 18446744073709551616, "tag": "\uE0001"}"#)?;
        for workflow in &mut agentic.workflows {
            workflow.findings.push(projections_extractor_agentic_workflows::finding_with(
                "acme",
                facts.clone(),
                "Audited.".to_owned(),
            ));
        }
        Ok(())
    });
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process::new(root.path());
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    let extraction = cx
        .finish(extract(&cx, |options| defaults(options).before(STAGE_GRAPH, [audit])).unwrap())
        .unwrap();
    let workflow = items(&extraction, "entities", "workflow")[0];
    let finding = workflow["data"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["kind"] == "acme")
        .unwrap_or_else(|| panic!("{workflow}"));
    assert_eq!(finding["downloads"], json!({"exactNumber": "18446744073709551616"}), "{finding}");
    assert_eq!(finding["tag"], "\u{E000}1", "{finding}");
}

#[test]
fn an_mcp_server_named_with_the_integer_mark_is_a_string_to_a_later_stage() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(
        workflows.join("triage.md"),
        "---\non: issues\nmcp-servers:\n  \"\u{E000}1\":\n    command: node\n---\nTriage.\n",
    )
    .unwrap();
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    for workflow in context.entities(kind = "workflow"):
        if workflow["data"]["mcpServers"] != ["\uE0001"]:
            fail("mcpServers are %r" % workflow["data"]["mcpServers"])
"#
        .to_owned(),
    };
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process {
        trusted: true,
        ..Process::new(root.path())
    };
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    collect_script(&cx, &script).unwrap();
}

#[test]
fn an_unknown_field_named_with_the_integer_mark_is_a_string_to_a_later_stage() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(workflows.join("triage.md"), "---\non: issues\n\"\u{E000}1\": true\n---\nTriage.\n").unwrap();
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    for workflow in context.entities(kind = "workflow"):
        data = workflow["data"]
        if data["unrecognized"] != ["\uE0001"]:
            fail("unrecognized is %r" % data["unrecognized"])
        if [entry["field"] for entry in data["unrecognizedValues"]] != ["\uE0001"]:
            fail("unrecognizedValues are %r" % data["unrecognizedValues"])
        if [finding["field"] for finding in data["findings"] if finding["kind"] == "unrecognized"] != ["\uE0001"]:
            fail("findings are %r" % data["findings"])
"#
        .to_owned(),
    };
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process {
        trusted: true,
        ..Process::new(root.path())
    };
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    collect_script(&cx, &script).unwrap();
}

#[test]
fn names_from_yaml_keys_are_strings_to_a_later_stage_and_parsed_ones_stay_as_parsed() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(
        workflows.join("keys.md"),
        "---\non:\n  \"\u{E000}1\": {}\njobs:\n  \"\u{E000}1\":\n    runs-on: ubuntu-latest\nsafe-outputs:\n  \"\u{E000}1\": {}\n  jobs:\n    \"\u{E000}1\": {}\n---\nKeys.\n",
    )
    .unwrap();
    fs::write(workflows.join("text.md"), "---\non: \"\u{E000}1\"\n---\nText.\n").unwrap();
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    for workflow in context.entities(kind = "workflow"):
        data = workflow["data"]
        events = [trigger["event"] for trigger in data["triggers"]]
        if events != ["\uE0001"]:
            fail("%s: triggers are %r" % (workflow["label"], data["triggers"]))
        if workflow["label"] != "keys":
            continue
        if data["custom"]["jobs"] != ["\uE0001"]:
            fail("custom is %r" % data["custom"])
        if data["safeOutputs"]["jobs"] != ["\uE0001"]:
            fail("safe-output jobs are %r" % data["safeOutputs"]["jobs"])
        if "\uE0001" not in [handler["kind"] for handler in data["safeOutputs"]["handlers"]]:
            fail("handlers are %r" % data["safeOutputs"]["handlers"])
"#
        .to_owned(),
    };
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process {
        trusted: true,
        ..Process::new(root.path())
    };
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    collect_script(&cx, &script).unwrap();
}

#[test]
fn a_finding_s_kind_is_written_as_a_stage_gave_it() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(workflows.join("triage.md"), "---\non: issues\n---\nTriage.\n").unwrap();
    // A team's stage, whose kinds start with the integer mark.
    let audit = Stage::new("acme/audit", |agentic| {
        for workflow in &mut agentic.workflows {
            workflow
                .findings
                .push(projections_extractor_agentic_workflows::finding("\u{E000}1", "Audited.".to_owned()));
            workflow.findings.push(projections_extractor_agentic_workflows::finding_with(
                "\u{E000}2",
                json!({}),
                "Audited again.".to_owned(),
            ));
        }
        Ok(())
    });
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process::new(root.path());
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    let extraction = cx
        .finish(extract(&cx, |options| defaults(options).before(STAGE_GRAPH, [audit])).unwrap())
        .unwrap();
    let workflow = items(&extraction, "entities", "workflow")[0];
    let kinds: Vec<&Value> = workflow["data"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| &finding["kind"])
        .collect();
    assert!(
        kinds.contains(&&json!("\u{E000}1")) && kinds.contains(&&json!("\u{E000}2")),
        "{workflow}"
    );
}

#[test]
fn a_secret_named_with_the_integer_mark_is_a_string_to_a_later_stage() {
    let root = tempfile::tempdir().unwrap();
    let workflows = root.path().join(".github/workflows");
    fs::create_dir_all(&workflows).unwrap();
    fs::write(
        workflows.join("triage.md"),
        "---\non: issues\nenv:\n  TOKEN: ${{ secrets['\u{E000}1'] }}\n---\nTriage.\n",
    )
    .unwrap();
    let script = Script {
        path: "extract.star".to_owned(),
        source: r#"load("@projections/agentic", "agentic")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return agentic.defaults(options).after(agentic.GRAPH, stage("acme/check", check))

def check(context):
    for workflow in context.entities(kind = "workflow"):
        if workflow["data"]["secrets"] != ["\uE0001"]:
            fail("secrets are %r" % workflow["data"]["secrets"])
"#
        .to_owned(),
    };
    let definition = json!({"id": "agentic", "extractor": "github-agentic-workflows", "inputs": {}});
    let process = Process {
        trusted: true,
        ..Process::new(root.path())
    };
    let cx = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    collect_script(&cx, &script).unwrap();
}
