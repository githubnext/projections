//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's routing macros composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its macros
//! are the example the README's "Extending" section shows.

use projections_extractor_phoenix_routing::{Macro, Options, STAGE_EVALUATE, Stage, arguments, defaults, extract, pipeline::Pipeline};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const ROUTER: &str = r#"defmodule ShopWeb.Router do
  use ShopWeb, :router

  pipeline :browser do
    plug :fetch_session
  end

  pipeline :admin do
    plug ShopWeb.RequireAdmin
  end

  scope "/", ShopWeb do
    pipe_through :browser
    get "/", PageController, :home
    health_check
  end

  admin_scope "/admin" do
    resources "/reports", ReportController, only: [:index]
  end
end
"#;

/// The team's macros: `health_check` draws the health route every service has (its scope's `HealthController`), and `admin_scope path do … end` is a
/// scope of the admin area's controllers that goes through the browser and admin pipelines.
fn macros() -> Stage {
    Stage::new("macros", |routing| {
        routing.dsl.define(
            "health_check",
            Macro::new(|evaluator, call, scope| {
                if let Err(error) = evaluator.expand(call.statement, r#"get "/up", HealthController, :show"#, scope) {
                    evaluator.unresolved(call.statement, error.to_string(), scope);
                }
            }),
        );
        routing.dsl.define(
            "admin_scope",
            Macro::new(|evaluator, call, scope| {
                let path = call.args.first().cloned();
                let (Some(path), Ok(mut args)) = (path, arguments("ShopWeb.Admin, as: :admin")) else {
                    evaluator.unresolved(call.statement, "admin_scope takes a path and a block", scope);
                    return;
                };
                args.insert(0, path);
                let mut admin = scope.clone();
                if let Err(error) = evaluator.expand(call.statement, "pipe_through [:browser, :admin]", &mut admin) {
                    evaluator.unresolved(call.statement, error.to_string(), scope);
                    return;
                }
                evaluator.scope(call.statement, &args, call.block, &admin);
            }),
        );
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_EVALUATE, [macros()])
}

/// The entities `pipeline` draw of an application whose router is `ROUTER`, by ID.
fn entities(compose: impl FnOnce(&Options) -> Pipeline) -> Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("lib/shop_web")).unwrap();
    fs::write(root.path().join("lib/shop_web/router.ex"), ROUTER).unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_routing_macros_compose_on_the_default() {
    let built_in = entities(defaults);
    let extended = entities(compose);

    // The built-in can't know the macros: the health check is unresolved, and the admin scope's routes are listed
    // under it as a condition, at the wrong path.
    assert!(built_in.keys().any(|id| id.starts_with("unresolved:")), "{:?}", built_in.keys());
    assert!(built_in.contains_key("route:/reports GET"), "{:?}", built_in.keys());
    assert!(!extended.keys().any(|id| id.starts_with("unresolved:")), "{:?}", extended.keys());

    let health = &extended["route:/up GET"];
    assert_eq!(health["data"]["module"], "ShopWeb.HealthController");
    assert_eq!(health["data"]["pipelines"], json!(["browser"]));
    assert_eq!(health["evidence"][0]["location"]["line"], 15);
    let reports = &extended["route:/admin/reports GET"]["data"];
    assert_eq!(reports["module"], "ShopWeb.Admin.ReportController");
    assert_eq!(reports["pipelines"], json!(["browser", "admin"]));

    // Everything else the built-in draws is there, as the built-in draws it.
    for (id, entity) in built_in
        .iter()
        .filter(|(id, _)| !id.starts_with("unresolved:") && *id != "route:/reports GET")
    {
        assert_eq!(extended.get(id), Some(entity), "{id}");
    }
}

#[test]
fn arguments_are_only_a_macros_arguments() {
    assert_eq!(arguments(r#""/admin", ShopWeb.Admin, as: :admin"#).unwrap().len(), 3);
    for elixir in ["\"/a\" do\nend", "\"/a\"\nget \"/b\""] {
        assert!(arguments(elixir).is_err(), "{elixir:?}");
    }
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("routes", [macros()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `routes`")
            && error.contains("phoenix-routes/files, phoenix-routes/evaluate, phoenix-routes/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "phoenix-routes/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("routes", [macros()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `routes`, which it doesn't have"), "{error}");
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
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
