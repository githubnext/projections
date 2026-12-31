//! Starlark scripts that compose the built-in (experimental, decision 0100): the conformance test (a script's convention
//! gives exactly the extraction the same convention in Rust does), what a script reads and may change of what the
//! what-if result says, and where its failures point.

use projections_extractor_arm::script::{Script, collect_script};
use projections_extractor_arm::{STAGE_CONTAINMENT, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The virtual network's type, which the conventions below leave out with its subnets.
const NETWORK: &str = "Microsoft.Network/virtualNetworks";

/// What `run` makes of the base fixture, in a run `trusted` or not: the normalized extraction, or its failure, and the
/// warnings either way.
fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let inputs = json!({"whatIfJsonPath": "base/what-if.json", "templateJsonPath": "base/main.json", "team": "platform"});
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": inputs});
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

/// A team's convention: it owns every resource, and leaves out the virtual network with its subnets.
const TEAMS: &str = r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/teams", teams(inputs["team"])))

def teams(team):
    def run(context):
        for network in context.entities(type = "Microsoft.Network/virtualNetworks"):
            context.remove(network["id"])
        for resource in context.entities(kind = "resource"):
            context.value(resource["id"], "team", team)
    return run
"#;

/// [`TEAMS`] as a Rust stage: what it removes, it removes from the resources too, so the later stages draw nothing to it.
fn teams() -> Stage {
    Stage::new("acme/teams", |database| {
        let mut removed: BTreeSet<String> = database
            .entities
            .values()
            .filter(|entity| entity["data"]["type"] == NETWORK)
            .filter_map(|entity| entity["id"].as_str().map(str::to_owned))
            .collect();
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
        database.entities.retain(|id, _| !removed.contains(id));
        database.resources.retain(|key, _| !removed.contains(key));
        database.relationships.retain(|r| {
            let touches = |end: &str| r[end].as_str().is_some_and(|id| removed.contains(id));
            !touches("from") && !touches("to")
        });
        for entity in database.entities.values_mut().filter(|entity| entity["kind"] == "resource") {
            entity["data"]["team"] = json!("platform");
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, _) = scripted(TEAMS);
    let (rust, _) = run_on(true, |cx| {
        extract(cx, |options| defaults(options).after(STAGE_CONTAINMENT, [teams()]))
    });
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    let (script, built_in) = (script.unwrap(), built_in.unwrap());
    assert_eq!(script, rust.unwrap());
    // The network and its two subnets, and the five references into them.
    assert_eq!(
        items(&script, "entities", "resource").len() + 3,
        items(&built_in, "entities", "resource").len()
    );
    assert_eq!(
        items(&script, "relationships", "references").len() + 5,
        items(&built_in, "relationships", "references").len()
    );
    assert!(
        items(&script, "entities", "resource")
            .iter()
            .all(|resource| resource["data"]["team"] == "platform")
    );
}

#[test]
fn a_script_reads_the_references_and_a_later_stage_still_marks_those_it_keeps() {
    let (read, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.REFERENCES, stage("acme/read", read))

def read(context):
    # The eighth, which only the template's dependsOn declares, is the dependencies stage's.
    if len(context.relationships(kind = "references")) != 7:
        fail("not every reference: %s" % context.relationships(kind = "references"))
"#,
    );
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    assert_eq!(read.unwrap(), built_in.unwrap());

    let (removed, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.REFERENCES, stage("acme/network", network))

def network(context):
    for network in context.entities(type = "Microsoft.Network/virtualNetworks"):
        context.remove(network["id"])
"#,
    );
    let removed = removed.unwrap();
    let references = items(&removed, "relationships", "references");
    assert_eq!(references.len(), 3, "{references:#?}");
    // The dependencies stage after the script still marks the references the template's dependsOn declares.
    assert_eq!(
        references.iter().filter(|r| r["data"]["dependsOn"] == true).count(),
        2,
        "{references:#?}"
    );
}

#[test]
fn a_stage_before_containment_that_draws_nothing_changes_nothing() {
    let (early, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).before(azure.CONTAINMENT, stage("acme/early", early))

def early(context):
    pass
"#,
    );
    let (built_in, _) = run_on(true, |cx| extract(cx, defaults));
    assert_eq!(early.unwrap(), built_in.unwrap());
}

#[test]
fn a_relationship_a_script_draws_first_stays_when_the_references_stage_finds_it_too() {
    let (extraction, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    pipeline = azure.defaults(options).after(azure.CONTAINMENT, stage("acme/relate", relate))
    return pipeline.after(azure.DEPENDENCIES, stage("acme/read", read))

def relate(context):
    machine = context.entities(type = "Microsoft.Compute/virtualMachines")[0]["id"]
    interface = context.entities(type = "Microsoft.Network/networkInterfaces")[0]["id"]
    context.relate("references", machine, interface)

def read(context):
    ids = [r["id"] for r in context.relationships()]
    if len(ids) != len(set(ids)):
        fail("an ID twice: %s" % ids)
"#,
    );
    let extraction = extraction.unwrap();
    let to_interface: Vec<&Value> = items(&extraction, "relationships", "references")
        .into_iter()
        .filter(|r| r["to"].as_str().unwrap().ends_with("/networkinterfaces/nic-api"))
        .collect();
    assert_eq!(to_interface.len(), 1, "{to_interface:#?}");
    let evidence = to_interface[0]["evidence"].to_string();
    assert!(evidence.contains("extract.star"), "the script's, drawn first: {}", to_interface[0]);
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_what_if_result_says() {
    let (extraction, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/first", first)).after("acme/first", stage("acme/second", second))

def first(context):
    for resource in context.entities(kind = "resource"):
        context.value(resource["id"], "reviewed", False)

def second(context):
    for resource in context.entities(kind = "resource"):
        context.value(resource["id"], "reviewed", True)
"#,
    );
    assert!(
        items(&extraction.unwrap(), "entities", "resource")
            .iter()
            .all(|resource| resource["data"]["reviewed"] == true)
    );

    let failed = first(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/rewrite", rewrite))

def rewrite(context):
    resource = context.entities(kind = "resource")[0]
    context.value(resource["id"], "type", "Microsoft.Web/sites")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("drew from"), "{}", failed.message);

    // A resource what-if leaves alone (NoChange) has no action, and a script can't give it one.
    let failed = first(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/create", create))

def create(context):
    nic = context.entities(type = "Microsoft.Network/networkInterfaces")[0]
    context.value(nic["id"], "action", "create")
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("\"action\" is a value"), "{}", failed.message);
    let failed = first(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/unmanaged", unmanaged))

def unmanaged(context):
    nic = context.entities(type = "Microsoft.Network/networkInterfaces")[0]
    context.value(nic["id"], "managed", False)
"#,
    );
    assert_eq!(failed.line, Some(9), "{}", failed.message);
    assert!(failed.message.contains("\"managed\" is a value"), "{}", failed.message);
}

#[test]
fn which_properties_hold_a_secret_is_data_the_resources_stage_is_given() {
    let (extraction, _) = scripted(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    resources = azure.resources(secret_words = ["Prefix"], identifiers = ["prefixes"])
    return azure.defaults(options).replace(azure.RESOURCES, resources).after(azure.CONTAINMENT, stage("acme/copy", copy))

def copy(context):
    for subnet in context.entities(type = "Microsoft.Network/virtualNetworks/subnets"):
        context.value(subnet["id"], "copied", subnet["data"]["values"]["properties"]["addressPrefix"])
"#,
    );
    let extraction = extraction.unwrap();
    let of_type = |wanted: &str| {
        items(&extraction, "entities", "resource")
            .into_iter()
            .filter(|resource| resource["data"]["type"] == wanted)
            .collect::<Vec<_>>()
    };
    let subnets = of_type("Microsoft.Network/virtualNetworks/subnets");
    assert_eq!(subnets.len(), 2);
    for subnet in subnets {
        assert_eq!(
            subnet["data"]["values"]["properties"]["addressPrefix"], "(sensitive value)",
            "{subnet}"
        );
        assert_eq!(subnet["data"]["copied"], "(sensitive value)", "{subnet}");
    }
    // A name ending in one of the identifiers only names what it holds.
    let network = of_type(NETWORK)[0];
    assert_eq!(
        network["data"]["values"]["properties"]["addressSpace"]["addressPrefixes"],
        json!(["10.40.0.0/16"])
    );

    let failed =
        first("load('@projections/azure', 'azure')\n\ndef pipeline(options, inputs):\n    return [azure.resources(secret_words = [''])]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("secretWords"), "{}", failed.message);
}

#[test]
fn a_value_or_attribute_that_starts_with_the_integer_mark_is_written_as_the_what_if_result_has_it() {
    let root = tempfile::tempdir().unwrap();
    let group = "/subscriptions/0/resourceGroups/rg";
    let (network, interface) = (
        format!("{group}/providers/Microsoft.Network/virtualNetworks/net"),
        format!("{group}/providers/Microsoft.Network/networkInterfaces/nic"),
    );
    let change = |id: &str, after: Value| json!({"changeType": "Create", "resourceId": id, "after": after});
    let result = json!({"status": "Succeeded", "changes": [
        change(&network, json!({"id": network, "type": "Microsoft.Network/virtualNetworks", "properties": {"tag": "\u{E000}123"}})),
        change(&interface, json!({"id": interface, "type": "Microsoft.Network/networkInterfaces", "properties": {"\u{E000}7": {"id": network}}})),
    ]});
    fs::write(root.path().join("what-if.json"), result.to_string()).unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let process = Process::new(root.path());
    let cx = process.context(root.path(), definition).with_files(vec!["what-if.json".to_owned()]);
    let extraction = cx.finish(projections_extractor_azure_what_if::collect(&cx).unwrap()).unwrap();
    let entity = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["data"]["type"] == "Microsoft.Network/virtualNetworks")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(entity["data"]["values"]["properties"]["tag"], "\u{E000}123", "{entity}");
    let reference = items(&extraction, "relationships", "references")[0];
    assert_eq!(reference["data"]["attributes"], json!(["\u{E000}7"]), "{reference}");
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).before(azure.CONTAINMENT, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    // An item's ID is a relationship's too: one the references stage draws later is never a script's.
    let failed = first(
        r#"load("@projections/azure", "azure")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return azure.defaults(options).after(azure.CONTAINMENT, stage("acme/note", note))

def note(context):
    context.add({"id": "references:a:b", "kind": "note", "label": "note"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("is an ID"), "{}", failed.message);

    let failed = first("load('@projections/azure', 'azure')\n\ndef pipeline(options, inputs):\n    return [azure.what_if(path = '')]\n");
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.whatIfJsonPath"), "{}", failed.message);
}

#[test]
fn a_script_runs_az_only_as_the_definition_s_inputs_say() {
    // The definition reads a saved result, so the CLI checks no program and declares no network for it.
    let (result, _) = scripted(
        "load('@projections/azure', 'azure')\n\ndef pipeline(options, inputs):\n    return azure.defaults(options).replace(azure.WHAT_IF, azure.what_if(template_file = 'base/main.bicep', resource_group = 'rg'))\n",
    );
    let error = format!("{:#}", result.unwrap_err());
    assert!(
        error.contains("runs az deployment what-if with options the definition's inputs don't name"),
        "{error}"
    );
    // Another saved result runs nothing.
    let (result, _) = scripted(
        "load('@projections/azure', 'azure')\n\ndef pipeline(options, inputs):\n    return azure.defaults(options).replace(azure.WHAT_IF, azure.what_if(path = 'base/what-if.json'))\n",
    );
    result.unwrap();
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
