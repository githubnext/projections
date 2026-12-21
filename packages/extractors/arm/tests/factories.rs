//! The factories and helpers work as their inputs do: the what-if stage and [`native`] reject what the definition's
//! inputs reject, before anything runs.

use projections_extractor_arm::{
    Native, Pipeline, WhatIf, containment, defaults, dependencies, extract, native, options, references_stage, resources, what_if,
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
            resources(),
            containment(),
            references_stage(),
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
