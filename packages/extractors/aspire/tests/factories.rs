//! The factories make the stages the built-in is made of: the evaluate stage names the kinds it was made with, so a
//! team's kinds reach it through its factory, not the state stages share.

use projections_extractor_aspire::{Kinds, Options, Pipeline, STAGE_EVALUATE, defaults, evaluate, extract, graph, hosts};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const PROJECT: &str =
    "<Project Sdk=\"Aspire.AppHost.Sdk/9.4.0\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n  </PropertyGroup>\n</Project>\n";

const APP_HOST: &str =
    "var builder = DistributedApplication.CreateBuilder(args);\n\nvar bus = builder.AddAcmeBus(\"bus\");\n\nbuilder.Build().Run();\n";

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let files = ["AppHost/AppHost.cs", "AppHost/AppHost.csproj"].map(str::to_owned).to_vec();
    let definition = json!({"id": "app-model", "extractor": "aspire-app-model", "inputs": {}});
    testing::extract(&testing::context(root, definition).with_files(files), |cx| {
        extract(cx, |_| pipeline)
    })
}

fn app_host() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("AppHost")).unwrap();
    fs::write(root.path().join("AppHost/AppHost.csproj"), PROJECT).unwrap();
    fs::write(root.path().join("AppHost/AppHost.cs"), APP_HOST).unwrap();
    root
}

#[test]
fn the_evaluate_stage_names_the_kinds_it_was_made_with() {
    let root = app_host();
    let root = root.path().canonicalize().unwrap();
    let bus = |extraction: Value| -> Value {
        let entities = extraction["entities"].as_array().unwrap();
        entities.iter().find(|entity| entity["id"] == "AppHost:bus").unwrap()["kind"].clone()
    };
    let acme = || {
        let mut kinds = Kinds::aspire();
        kinds.define("AddAcmeBus", "broker");
        kinds
    };
    assert_eq!(bus(run(&root, defaults(&Options::default())).unwrap()), "resource");
    let by_hand = Pipeline::from(vec![hosts(vec![], vec![], false), evaluate(acme()), graph()]);
    assert_eq!(bus(run(&root, by_hand).unwrap()), "broker");
    let replaced = defaults(&Options::default()).replace(STAGE_EVALUATE, evaluate(acme()));
    assert_eq!(bus(run(&root, replaced).unwrap()), "broker");
}
