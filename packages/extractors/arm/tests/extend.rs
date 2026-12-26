//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are the
//! examples the README's "Extending" section shows.

use projections_extractor_arm::{
    Options, Pipeline, SENSITIVE, STAGE_REFERENCES, STAGE_RESOURCES, Secrets, Stage, back_references, defaults, extract, lookup, resources,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const VM: &str =
    "/subscriptions/4f6c2b1e-9a3d-4c57-8e21-6b0d9f3a7c45/resourcegroups/rg-shop-prod/providers/microsoft.compute/virtualmachines/vm-api";
const VAULT: &str =
    "/subscriptions/4f6c2b1e-9a3d-4c57-8e21-6b0d9f3a7c45/resourcegroups/rg-shop-prod/providers/microsoft.keyvault/vaults/kv-shop-prod";

/// The team's secret naming: a property whose name has `pepper` in it holds the pepper its passwords are hashed with.
fn peppers() -> Secrets {
    let mut secrets = Secrets::default();
    secrets.words.push("pepper".into());
    secrets
}

/// The team's convention: a resource's `keyVault` tag names the vault it reads its secrets from, which its properties
/// never mention.
fn vaults() -> Stage {
    Stage::new("vaults", |database| {
        for (key, resource) in &database.resources {
            let Some(name) = resource.payload["tags"]["keyVault"].as_str() else {
                continue;
            };
            if let Some(vault) = lookup(&database.resources, "Microsoft.KeyVault/vaults", name) {
                let reference = database.references.entry((key.clone(), vault)).or_default();
                reference.attributes.insert("tags.keyVault".into());
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in: its resources stage made with the team's secret naming, and a stage after
/// the references stage.
fn compose(options: &Options) -> Pipeline {
    defaults(options)
        .replace(STAGE_RESOURCES, resources(peppers(), back_references()))
        .after(STAGE_REFERENCES, [vaults()])
}

/// The head fixture's what-if result, with the VM tagged with its vault and a pepper.
fn what_if() -> Value {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../azure-what-if/tests/fixtures/head/what-if.json");
    let mut result: Value = serde_json::from_str(&fs::read_to_string(fixture).unwrap()).unwrap();
    for change in result["changes"].as_array_mut().unwrap() {
        if change["resourceId"].as_str().unwrap().to_lowercase() == VM {
            change["after"]["tags"] = json!({"keyVault": "kv-shop-prod", "hashPepper": "salt-and-pepper"});
        }
    }
    result
}

/// The extraction `pipeline` make of the result, with the head fixture's compiled template.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("what-if.json"), what_if().to_string()).unwrap();
    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../azure-what-if/tests/fixtures/head/main.json");
    fs::copy(template, root.path().join("main.json")).unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if",
        "inputs": {"whatIfJsonPath": "what-if.json", "templateJsonPath": "main.json"}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap()
}

fn reference<'a>(extraction: &'a Value, from: &str, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["kind"] == "references" && edge["from"] == from && edge["to"] == to)
}

#[test]
fn a_teams_secret_naming_and_vault_tags_compose_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    // The built-in can't know the team's names: it shows the pepper and draws no reference from the tag.
    assert_eq!(entity(&built_in, VM)["data"]["values"]["tags"]["hashPepper"], "salt-and-pepper");
    assert!(reference(&built_in, VM, VAULT).is_none());

    assert_eq!(entity(&extended, VM)["data"]["values"]["tags"]["hashPepper"], SENSITIVE);
    assert_eq!(entity(&extended, VM)["data"]["values"]["tags"]["keyVault"], "kv-shop-prod");
    assert_eq!(
        reference(&extended, VM, VAULT).unwrap()["data"],
        json!({"attributes": ["tags.keyVault"]})
    );

    // Everything else is as the built-in draws it: the same entities, relationships and metadata.
    let mut restored = extended.clone();
    restored["relationships"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| !(edge["kind"] == "references" && edge["from"] == VM && edge["to"] == VAULT));
    for entity in restored["entities"].as_array_mut().unwrap() {
        if entity["id"] == VM {
            entity["data"]["values"]["tags"]["hashPepper"] = json!("salt-and-pepper");
        }
    }
    assert_eq!(restored, built_in);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("graph", [vaults()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `graph`") && error.contains("azure-what-if/what-if, azure-what-if/resources, azure-what-if/containment, azure-what-if/references, azure-what-if/dependencies"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "azure-what-if/what-if",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("graph", [vaults()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `graph`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = |options: &Options| {
        defaults(options)
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition(&Options::default()).check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
