//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject.

use projections_extractor_agentic_workflows::{
    Classes, Groups, Pipeline, capabilities_stage, extract, files, graph, groups_stage, locks, options, workflow_files, workflows,
};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_files_stage_and_workflow_files_reject_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "agents", "extractor": "github-agentic-workflows", "inputs": {}});
    let list = |globs: &[&str]| globs.iter().map(|glob| (*glob).to_owned()).collect::<Vec<_>>();
    for (paths, exclude, inputs) in [
        (Some(list(&[])), list(&[]), json!({"paths": []})),
        (Some(list(&[""])), list(&[]), json!({"paths": [""]})),
        (Some(list(&["*.md", " "])), list(&[]), json!({"paths": ["*.md", " "]})),
        (None, list(&[""]), json!({"exclude": [""]})),
    ] {
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![
            files(paths.clone(), exclude.clone()),
            workflows(Classes::default()),
            locks(),
            capabilities_stage(Classes::default()),
            groups_stage(Groups::default()),
            graph(),
        ]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
        let helper = workflow_files(&cx, paths.as_deref(), &exclude).expect_err(&inputs.to_string());
        assert_eq!(format!("{helper:#}"), format!("{input:#}"), "{inputs}");
    }
}

/// A glob `inputs.groups` or `inputs.classes` declares with a `\` is refused, on every system, rather than matching
/// nothing.
#[test]
fn a_group_or_class_glob_with_a_backslash_is_refused() {
    for inputs in [
        json!({"groups": {"bot": ".github\\workflows\\bot-*.md"}}),
        json!({"classes": {"guardrail": [".github\\skills\\*"]}}),
    ] {
        let failure = options(&json!({"inputs": inputs})).unwrap_err();
        assert!(
            format!("{failure:#}").contains("Use / to separate the folders of a declared path, not \\: .github\\"),
            "{failure:#}"
        );
    }
}

#[test]
fn a_group_s_single_glob_is_checked_as_a_list_of_one_is() {
    for glob in ["", " "] {
        let single = options(&json!({"inputs": {"groups": {"bot": glob}}})).expect_err(glob);
        let list = options(&json!({"inputs": {"groups": {"bot": [glob]}}})).unwrap_err();
        assert_eq!(format!("{single:#}"), format!("{list:#}"), "{glob:?}");
    }
}
