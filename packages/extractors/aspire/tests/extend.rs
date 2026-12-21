//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stage is the
//! example the README's "Extending" section shows.

use projections_extractor_aspire::{Kinds, Options, Pipeline, STAGE_EVALUATE, Stage, defaults, evaluate, extract};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};
use std::fs;

const PROJECT: &str = r#"<Project Sdk="Aspire.AppHost.Sdk/9.4.0">
  <PropertyGroup>
    <OutputType>Exe</OutputType>
  </PropertyGroup>
</Project>
"#;

const APP_HOST: &str = r#"var builder = DistributedApplication.CreateBuilder(args);

var bus = builder.AddAcmeBus("bus");
var ledger = builder.AddAcmeLedger("ledger");
var cache = builder.AddRedis("cache");

builder.AddProject("orders", "../Orders/Orders.csproj")
    .WithReference(bus)
    .WithReference(ledger)
    .WaitFor(cache);

builder.Build().Run();
"#;

/// The team's own integration package adds its message bus and its ledger database with methods Aspire doesn't name.
fn integrations() -> Kinds {
    let mut kinds = Kinds::aspire();
    kinds.define("AddAcmeBus", "broker").define("AddAcmeLedger", "database-server");
    kinds
}

/// The convention on top of the built-in: its evaluate stage made with the team's kinds.
fn compose() -> Pipeline {
    defaults(&Options::default()).replace(STAGE_EVALUATE, evaluate(integrations()))
}

fn collect(pipeline: Pipeline) -> anyhow::Result<Value> {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("AppHost/AppHost.csproj", PROJECT),
        ("AppHost/AppHost.cs", APP_HOST),
        ("Orders/Orders.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />\n"),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let root = root.path().canonicalize().unwrap();
    let files = ["AppHost/AppHost.cs", "AppHost/AppHost.csproj", "Orders/Orders.csproj"]
        .map(str::to_owned)
        .to_vec();
    let definition = json!({"id": "app-model", "extractor": "aspire-app-model", "inputs": {}});
    testing::extract(&testing::context(&root, definition).with_files(files), |cx| {
        extract(cx, |_| pipeline)
    })
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    let entities = extraction["entities"].as_array().unwrap();
    entities
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {entities:?}"))
}

#[test]
fn a_teams_integrations_compose_on_the_built_in() {
    let built_in = collect(defaults(&Options::default())).unwrap();
    let extended = collect(compose()).unwrap();
    for (id, kind) in [("AppHost:bus", "broker"), ("AppHost:ledger", "database-server")] {
        let before = entity(&built_in, id);
        assert_eq!(before["kind"], "resource", "{before}");
        let after = entity(&extended, id);
        assert_eq!(after["kind"], kind);
        // What the built-in reads of the resource is kept: the method that adds it, where, its relationships.
        assert_eq!(after["data"], before["data"]);
        assert_eq!(after["evidence"], before["evidence"]);
    }
    // The rest of the model is the built-in's, as it draws it.
    for id in ["app-host:AppHost", "AppHost:cache", "AppHost:orders"] {
        assert_eq!(entity(&extended, id), entity(&built_in, id));
    }
    assert_eq!(extended["relationships"], built_in["relationships"]);
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let error = collect(defaults(&Options::default()).before("parse", [Stage::new("mine", |_| Ok(()))])).unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `parse`, which it doesn't have; its stages are aspire-app-model/hosts, aspire-app-model/evaluate, aspire-app-model/graph"),
        "{error:#}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = collect(
        defaults(&Options::default())
            .before(
                "aspire-app-model/hosts",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("parse", [Stage::new("mine", |_| Ok(()))]),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `parse`, which it doesn't have"),
        "{error:#}"
    );
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let error = format!("{:#}", collect(composition()).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

const REDEFINED: &str = r#"var builder = DistributedApplication.CreateBuilder(args);

var token = builder.AddParameter("token", "secret-value", secret: true);
builder.AddProject("orders", "../Orders/Orders.csproj").WithReference(token);

builder.Build().Run();
"#;

/// A kind a team defines for one of Aspire's own methods names the resource's kind only: its arguments are read, and
/// a secret parameter's value redacted, as the method's own kind says.
#[test]
fn a_defined_kind_keeps_how_the_methods_arguments_are_read() {
    let collect = |pipeline: Pipeline| {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in [
            ("AppHost/AppHost.csproj", PROJECT),
            ("AppHost/AppHost.cs", REDEFINED),
            ("Orders/Orders.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />\n"),
        ] {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let root = root.path().canonicalize().unwrap();
        let files = ["AppHost/AppHost.cs", "AppHost/AppHost.csproj", "Orders/Orders.csproj"]
            .map(str::to_owned)
            .to_vec();
        let definition = json!({"id": "app-model", "extractor": "aspire-app-model", "inputs": {}});
        testing::extract(&testing::context(&root, definition).with_files(files), |cx| {
            extract(cx, |_| pipeline)
        })
        .unwrap()
    };
    let mut redefine = Kinds::aspire();
    redefine.define("AddParameter", "credential").define("AddProject", "service");
    let built_in = collect(defaults(&Options::default()));
    let redefined = collect(defaults(&Options::default()).replace(STAGE_EVALUATE, evaluate(redefine)));
    for (id, kind) in [("AppHost:token", "credential"), ("AppHost:orders", "service")] {
        assert_eq!(entity(&redefined, id)["kind"], kind);
        assert_eq!(entity(&redefined, id)["data"], entity(&built_in, id)["data"], "{id}");
    }
    assert_eq!(entity(&redefined, "AppHost:token")["data"]["secret"], true);
    assert!(!redefined.to_string().contains("secret-value"), "{redefined}");
    assert_eq!(entity(&redefined, "AppHost:orders")["data"]["project"], "Orders/Orders.csproj");
}
