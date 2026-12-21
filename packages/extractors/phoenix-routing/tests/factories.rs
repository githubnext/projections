//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_phoenix_routing::{entities_stage, evaluate, extract, files, options, pipeline::Pipeline};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_needs_a_router_as_inputs_router_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let by_hand = Pipeline::from(vec![files(Some(vec![])), evaluate(), entities_stage()]);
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
        let by_hand = Pipeline::from(vec![files(Some(given)), evaluate(), entities_stage()]);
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
