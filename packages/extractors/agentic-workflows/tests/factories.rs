//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject.

use projections_extractor_agentic_workflows::{
    Classes, Groups, Pipeline, capabilities_stage, defaults, extract, files, graph, groups_stage, locks, options, workflow_files, workflows,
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

#[test]
fn a_group_s_single_glob_is_checked_as_a_list_of_one_is() {
    for glob in ["", " "] {
        let single = options(&json!({"inputs": {"groups": {"bot": glob}}})).expect_err(glob);
        let list = options(&json!({"inputs": {"groups": {"bot": [glob]}}})).unwrap_err();
        assert_eq!(format!("{single:#}"), format!("{list:#}"), "{glob:?}");
    }
}

#[test]
fn a_workflow_glob_beside_the_project_selects_what_it_finds() {
    let root = tempfile::tempdir().unwrap();
    for (file, text) in [
        ("packages/app/README.md", "app"),
        (
            "packages/shared/.github/workflows/triage.md",
            "---\non: issues\nimports: [shared/tools.md]\n---\nTriage.\n",
        ),
        ("packages/shared/.github/workflows/triage.lock.yml", "name: triage\n"),
        (
            "packages/shared/.github/workflows/shared/tools.md",
            "---\nnetwork:\n  allowed: [github]\n---\n",
        ),
        ("packages/shared/.github/workflows/README.md", "Workflows."),
        ("packages/shared/docs/guide.md", "A guide."),
        ("packages/app/docs/notes.md", "Notes."),
    ] {
        std::fs::create_dir_all(root.path().join(file).parent().unwrap()).unwrap();
        std::fs::write(root.path().join(file), text).unwrap();
    }
    let scoped = |paths: &str, scope: Option<Vec<&str>>| {
        let definition = json!({"id": "agents", "extractor": "github-agentic-workflows", "inputs": {"paths": [paths]}});
        let mut request = testing::request(root.path(), definition, true);
        request["repository"]["mode"] = json!("materialized");
        request["repository"]["project"] = json!("packages/app");
        if let Some(scope) = scope {
            request["repository"]["scope"] = json!(scope);
        }
        projections_extractor_sdk::Context::new("github-agentic-workflows", request).unwrap()
    };
    let context = |paths: &str| scoped(paths, None);
    let cx = context("../shared/.github/workflows/*.md");
    let found = workflow_files(&cx, Some(&["../shared/.github/workflows/*.md".to_owned()]), &[]).unwrap();
    // Present, and selected to be read: never a workflow found but left unread.
    assert_eq!(found, ["../shared/.github/workflows/triage.md"]);
    assert!(cx.missing_inputs().is_empty());
    // Read with its lock and imports beside it.
    let extraction = extract(&cx, defaults).unwrap().to_string();
    assert!(extraction.contains("../shared/.github/workflows/triage.md"), "{extraction}");
    assert!(extraction.contains("../shared/.github/workflows/shared/tools.md"), "{extraction}");
    assert!(!extraction.contains("lock-missing"), "{extraction}");
    // Documentation beside the project is no workflow: the anchor is missing.
    let cx = context("../shared/docs/*.md");
    let found = workflow_files(&cx, Some(&["../shared/docs/*.md".to_owned()]), &[]).unwrap();
    assert_eq!(found, ["../shared/docs/guide.md"]);
    assert_eq!(cx.missing_inputs(), ["../shared/docs/*.md"]);
    // So is one that leaves the project and comes back to documentation in it.
    let cx = context("../app/docs/*.md");
    let found = workflow_files(&cx, Some(&["../app/docs/*.md".to_owned()]), &[]).unwrap();
    assert_eq!(found, ["docs/notes.md"]);
    assert_eq!(cx.missing_inputs(), ["../app/docs/*.md"]);
    // A workflow beside the project anchors only the glob that finds it, never one that stays in the project.
    let paths = ["**/*.md".to_owned(), "../shared/.github/workflows/*.md".to_owned()];
    let cx = context("**/*.md");
    workflow_files(&cx, Some(&paths), &[]).unwrap();
    assert_eq!(cx.missing_inputs(), ["**/*.md"]);
    // An exclusion is resolved as the inclusion is: the same glob, however it climbs, leaves out what it selects.
    let glob = "../../packages/shared/.github/workflows/*.md";
    let cx = context(glob);
    assert!(
        workflow_files(&cx, Some(&[glob.to_owned()]), &[glob.to_owned()])
            .unwrap()
            .is_empty()
    );
    // A path the declared scope doesn't hold is an error, as any subject anchor outside it is.
    let path = "../shared/.github/workflows/triage.md";
    let cx = scoped(path, Some(vec!["packages/app"]));
    assert!(workflow_files(&cx, Some(&[path.to_owned()]), &[]).is_err());
}
