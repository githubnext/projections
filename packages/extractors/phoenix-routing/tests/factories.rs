//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_phoenix_routing::{entities_stage, evaluate, extract, files, pipeline::Pipeline};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_needs_a_router_as_inputs_router_does() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "phoenix-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let by_hand = Pipeline::from(vec![files(Some(vec![])), evaluate(), entities_stage()]);
    let error = format!("{:#}", extract(&cx, |_| by_hand).unwrap_err());
    assert_eq!(error, "inputs.router must name at least one router file");
}
