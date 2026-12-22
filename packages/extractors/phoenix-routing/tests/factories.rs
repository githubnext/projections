//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_phoenix_routing::{Dsl, entities_stage, evaluate, extract, files, options, pipeline::Pipeline};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_needs_a_router_as_inputs_router_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let by_hand = Pipeline::from(vec![files(Some(vec![])), evaluate(Dsl::phoenix()), entities_stage()]);
    let error = format!("{:#}", extract(&cx, |_| by_hand).unwrap_err());
    assert_eq!(
        error,
        "inputs.router doesn't name router files: name each router to read, such as lib/shop_web/router.ex, or leave it out to find them. First: inputs.router must name at least one router file"
    );
}

#[test]
fn the_files_stage_checks_each_router_as_inputs_router_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    for router in [vec![""], vec![" "], vec!["lib/web/router.ex", "a\0b"]] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let given = router.iter().map(|path| (*path).to_owned()).collect();
        let by_hand = Pipeline::from(vec![files(Some(given)), evaluate(Dsl::phoenix()), entities_stage()]);
        let failure = extract(&cx, |_| by_hand).expect_err(&format!("{router:?}"));
        let input = options(&json!({"inputs": {"router": router}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{router:?}");
    }
}

#[test]
fn a_single_router_is_checked_as_a_list_of_one_is() {
    for router in ["", " "] {
        let single = options(&json!({"inputs": {"router": router}})).expect_err(router);
        let list = options(&json!({"inputs": {"router": [router]}})).unwrap_err();
        assert_eq!(format!("{single:#}"), format!("{list:#}"), "{router:?}");
    }
}

#[test]
fn the_evaluate_stage_evaluates_with_the_dsl_it_was_made_with() {
    use projections_extractor_phoenix_routing::{Macro, STAGE_EVALUATE, defaults};
    use projections_extractor_sdk::repository_files;
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("lib/shop_web")).unwrap();
    let router = "defmodule ShopWeb.Router do\n  use ShopWeb, :router\n\n  scope \"/\", ShopWeb do\n    health_check\n  end\nend\n";
    std::fs::write(root.path().join("lib/shop_web/router.ex"), router).unwrap();
    let mut dsl = Dsl::phoenix();
    dsl.define(
        "health_check",
        Macro::new(|evaluator, call, scope| {
            if let Err(error) = evaluator.expand(call.statement, r#"get "/up", HealthController, :show"#, scope) {
                evaluator.unresolved(call.statement, error.to_string(), scope);
            }
        }),
    );
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let run = |compose: Box<dyn FnOnce(&projections_extractor_phoenix_routing::Options) -> Pipeline>| {
        let cx = testing::context(root.path(), definition.clone()).with_files(repository_files(root.path()).unwrap());
        testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
    };
    let routes = |extraction: &serde_json::Value| -> Vec<String> {
        let entities = extraction["entities"].as_array().unwrap();
        entities
            .iter()
            .filter(|entity| entity["kind"] == "route")
            .map(|entity| entity["label"].to_string())
            .collect()
    };
    let built_in = run(Box::new(defaults));
    assert!(routes(&built_in).is_empty(), "{built_in}");
    let by_hand = run(Box::new(move |_| {
        Pipeline::from(vec![files(None), evaluate(dsl), entities_stage()])
    }));
    let replaced = run(Box::new(|options| {
        let mut dsl = Dsl::phoenix();
        dsl.define(
            "health_check",
            Macro::new(|evaluator, call, scope| {
                let _ = evaluator.expand(call.statement, r#"get "/up", HealthController, :show"#, scope);
            }),
        );
        defaults(options).replace(STAGE_EVALUATE, evaluate(dsl))
    }));
    assert_eq!(routes(&by_hand).len(), 1, "{by_hand}");
    assert_eq!(routes(&by_hand), routes(&replaced));
}
