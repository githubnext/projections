//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's routing helpers composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its helpers
//! are the example the README's "Extending" section shows.

use projections_extractor_rails_routing::options::Options as Inputs;
use projections_extractor_rails_routing::{Dsl, Method, Options, Pipeline, STAGE_EVALUATE, Stage, defaults, evaluate_stage, extract};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};
use std::fs;

const ROUTES: &str = r#"Rails.application.routes.draw do
  resources :products, only: %i[index show]
  api_version 2 do
    resources :orders, only: %i[index create]
  end
  health_check
  namespace :admin do
    resources :users, only: :index
  end
end
"#;

/// The team's helpers: `api_version N do … end` scopes its routes under `vN` (path, controller module and name), and
/// `health_check` draws the health route every service has.
fn helpers() -> Dsl {
    let mut dsl = Dsl::rails();
    dsl.define(
        "api_version",
        Method::new(|mapper, expr, call, _| {
            let version = call.positional().next().map(|v| v.text.clone()).unwrap_or_default();
            let body = call.block.as_ref().map_or(&[][..], |block| &block.body[..]);
            let options = Options::from_ruby(&format!("path: \"v{version}\", module: \"v{version}\", as: \"v{version}\""))?;
            mapper.scope_block(expr, &options, None, body)
        }),
    );
    dsl.define(
        "health_check",
        Method::new(|mapper, expr, _, _| mapper.expand(expr, r#"get "/up", to: "rails/health#show", as: :rails_health_check"#)),
    );
    dsl
}

/// The convention on top of the built-in: its evaluate stage made with the team's helpers.
fn compose(options: &Inputs) -> Pipeline {
    defaults(options).replace(STAGE_EVALUATE, evaluate_stage(helpers()))
}

/// A stage of the team's own, for compositions.
fn mine() -> Stage {
    Stage::new("mine", |_| Ok(()))
}

/// The entities `compose` draws of an application whose routes file is `ROUTES`, by ID.
fn entities(compose: impl FnOnce(&Inputs) -> Pipeline) -> serde_json::Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("config")).unwrap();
    fs::write(root.path().join("config/routes.rb"), ROUTES).unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_routing_helpers_compose_on_the_default() {
    let built_in = entities(defaults);
    let extended = entities(compose);

    // The built-in can't know the helpers, so it lists them as unresolved.
    let unresolved: Vec<&String> = built_in.keys().filter(|id| id.starts_with("unresolved:")).collect();
    assert_eq!(unresolved.len(), 2, "{unresolved:?}");
    assert!(!extended.keys().any(|id| id.starts_with("unresolved:")), "{:?}", extended.keys());

    // The versioned scope's routes, with its path, controller module and name.
    let index = &extended["route:/v2/orders GET"]["data"];
    assert_eq!(index["controller"], "v2/orders");
    assert_eq!(index["name"], "v2_orders");
    assert!(extended.contains_key("route:/v2/orders POST"));
    // The health route, its evidence the helper's call.
    let health = &extended["route:/up GET"];
    assert_eq!(health["data"]["signature"], "rails/health#show as rails_health_check");
    assert_eq!(health["evidence"][0]["location"]["line"], 6);

    // Everything else the built-in draws is there, as the built-in draws it.
    for (id, entity) in built_in.iter().filter(|(id, _)| !id.starts_with("unresolved:")) {
        assert_eq!(extended.get(id), Some(entity), "{id}");
    }
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let error = extract(&cx, |options| defaults(options).after("routes", [mine()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `routes`") && error.contains("rails-routes/files, rails-routes/evaluate, rails-routes/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "rails-routes/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("routes", [mine()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `routes`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Inputs::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn an_expansion_over_several_lines_is_at_the_helpers_line() {
    let mut expansion = Dsl::rails();
    expansion.define(
        "health_check",
        Method::new(|mapper, expr, _, _| {
            mapper.expand(
                expr,
                "namespace :health do\n  get \"live\", to: \"probes#live\"\n  get \"ready\", to: \"probes#ready\"\nend\n",
            )
        }),
    );
    let extended = entities(|options| defaults(options).replace(STAGE_EVALUATE, evaluate_stage(expansion)));
    for id in ["route:/health/live GET", "route:/health/ready GET"] {
        assert_eq!(extended[id]["evidence"][0]["location"]["line"], 6, "{id}");
    }
}

#[test]
fn keyword_options_in_ruby_are_only_keyword_options() {
    let options = Options::from_ruby(r#"path: "v2", module: "v2""#).unwrap();
    assert_eq!(options.name("module").as_deref(), Some("v2"));
    for ruby in [
        "123",
        "",
        r#""v2", path: "v2""#,
        "path: \"v2\"\nget \"x\"",
        "path: \"v2\" do\nend",
        "**rest",
    ] {
        assert!(Options::from_ruby(ruby).is_err(), "{ruby:?}");
    }
}
