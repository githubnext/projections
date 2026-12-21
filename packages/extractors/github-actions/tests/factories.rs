//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_github_actions::{Pipeline, extract, graph, jobs, options, workflow};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_workflow_stage_rejects_what_inputs_workflow_path_rejects() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "ci", "extractor": "github-actions-jobs", "inputs": {"workflowPath": "ci.yml"}});
    for path in ["", " ", "ci\0.yml"] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![workflow(path.into()), jobs(), graph()]);
        let failure = extract(&cx, |_| by_hand).expect_err(path);
        let input = options(&json!({"inputs": {"workflowPath": path}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{path:?}");
    }
}
