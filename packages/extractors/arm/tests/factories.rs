//! The factories and helpers work as their inputs do: the what-if stage and [`native`] reject what the definition's
//! inputs reject, before anything runs.

use projections_extractor_arm::{
    Native, Pipeline, Secrets, WhatIf, back_references, containment, defaults, dependencies, extract, native, options, references_stage,
    resources, what_if,
};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};

fn template(fields: Value) -> Native {
    let mut native = Native {
        template_file: Some("main.bicep".into()),
        resource_group: Some("rg".into()),
        ..Native::default()
    };
    if let Some(scope) = fields["scope"].as_str() {
        native.scope = scope.into();
    }
    if let Some(az) = fields["azPath"].as_str() {
        native.az = az.into();
    }
    if fields.get("resourceGroup").is_some_and(Value::is_null) {
        native.resource_group = None;
    }
    if let Some(parameters) = fields["parameters"].as_array() {
        native.parameters = parameters.iter().map(|parameter| parameter.as_str().unwrap().to_owned()).collect();
    }
    native
}

#[test]
fn the_what_if_stage_and_native_reject_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let base = json!({"templateFile": "main.bicep", "resourceGroup": "rg"});
    let with = |extra: Value| {
        let mut inputs = base.clone();
        inputs.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        inputs.as_object_mut().unwrap().retain(|_, value| !value.is_null());
        inputs
    };
    for fields in [
        json!({"scope": "bogus"}),
        json!({"scope": "sub"}),
        json!({"resourceGroup": null}),
        json!({"azPath": ""}),
        json!({"parameters": ["@x"]}),
        json!({"parameters": ["a=b", "../x.json"]}),
        json!({"parameters": [""]}),
    ] {
        let input = options(&json!({"inputs": with(fields.clone())})).unwrap_err();
        let cx = testing::trusted(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![
            what_if(WhatIf::Native(template(fields.clone()))),
            resources(Secrets::default(), back_references()),
            containment(),
            references_stage(back_references()),
            dependencies(),
        ]);
        let failure = extract(&cx, |_| by_hand).expect_err(&fields.to_string());
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{fields}");
        let helper = native(root.path(), &template(fields.clone()), &cx).expect_err(&fields.to_string());
        assert_eq!(format!("{helper:#}"), format!("{input:#}"), "{fields}");
    }
}

#[test]
fn the_what_if_stage_rejects_empty_paths_as_the_inputs_do() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    for (given, inputs) in [
        (
            WhatIf::Json {
                what_if: String::new(),
                template: None,
            },
            json!({"whatIfJsonPath": ""}),
        ),
        (
            WhatIf::Json {
                what_if: "missing.json".into(),
                template: Some(" ".into()),
            },
            json!({"whatIfJsonPath": "missing.json", "templateJsonPath": " "}),
        ),
        (WhatIf::Native(Native::default()), json!({})),
    ] {
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = defaults(&projections_extractor_arm::Options::default()).replace("azure-what-if/what-if", what_if(given));
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

const VM: &str =
    "/subscriptions/4f6c2b1e-9a3d-4c57-8e21-6b0d9f3a7c45/resourcegroups/rg-shop-prod/providers/microsoft.compute/virtualmachines/vm-api";
const VAULT: &str =
    "/subscriptions/4f6c2b1e-9a3d-4c57-8e21-6b0d9f3a7c45/resourceGroups/rg-shop-prod/providers/Microsoft.KeyVault/vaults/kv-shop-prod";

/// The extraction `pipeline` makes of the head fixture's what-if result, its VM with a pepper and a back-reference to
/// its vault.
fn extraction(pipeline: Pipeline) -> Value {
    use projections_extractor_sdk::repository_files;
    use std::path::Path;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../azure-what-if/tests/fixtures/head/what-if.json");
    let mut result: Value = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    for change in result["changes"].as_array_mut().unwrap() {
        if change["resourceId"].as_str().unwrap().to_lowercase() == VM {
            change["after"]["tags"] = json!({"hashPepper": "salt-and-pepper"});
            change["after"]["properties"]["backedUpBy"] = json!({"id": VAULT});
        }
    }
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("what-if.json"), result.to_string()).unwrap();
    let definition = json!({"id": "azure", "extractor": "azure-what-if", "inputs": {"whatIfJsonPath": "what-if.json"}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let given = WhatIf::Json {
        what_if: "what-if.json".into(),
        template: None,
    };
    let mut stages = pipeline.0;
    stages.insert(0, what_if(given));
    testing::extract(&cx, |cx| extract(cx, |_| Pipeline::from(stages))).unwrap()
}

#[test]
fn the_resources_and_references_stages_read_with_the_rules_they_were_made_with() {
    use projections_extractor_arm::SENSITIVE;
    let vm = |extraction: &Value| -> Value {
        let entities = extraction["entities"].as_array().unwrap();
        entities.iter().find(|entity| entity["id"] == VM).unwrap()["data"]["values"]["tags"]["hashPepper"].clone()
    };
    let references_vault = |extraction: &Value| -> bool {
        let relationships = extraction["relationships"].as_array().unwrap();
        relationships
            .iter()
            .any(|edge| edge["kind"] == "references" && edge["from"] == VM && edge["to"].as_str().unwrap().ends_with("kv-shop-prod"))
    };
    let built_in = extraction(Pipeline::from(vec![
        resources(Secrets::default(), back_references()),
        containment(),
        references_stage(back_references()),
        dependencies(),
    ]));
    assert_eq!(vm(&built_in), "salt-and-pepper");
    assert!(references_vault(&built_in), "{built_in}");
    let mut secrets = Secrets::default();
    secrets.words.push("pepper".into());
    let mut backed_up = back_references();
    backed_up.push("backedUpBy".into());
    let teams = extraction(Pipeline::from(vec![
        resources(secrets, backed_up.clone()),
        containment(),
        references_stage(backed_up),
        dependencies(),
    ]));
    assert_eq!(vm(&teams), SENSITIVE);
    assert!(!references_vault(&teams), "{teams}");
}
