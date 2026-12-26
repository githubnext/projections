//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, before they read
//! anything, and a pipeline made by hand from the options the definition gives reads the projects as it does.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_xcode_project::{
    Options, Pipeline, defaults, extract, graph, limitations, options, pins, projects, read_targets, targets,
};
use serde_json::{Value, json};
use std::path::Path;

fn harbor() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../xcode-modules/tests/fixtures/harbor-app")
        .canonicalize()
        .unwrap()
}

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn by_hand(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        projects(options.projects.clone()),
        targets(options.configuration.clone(), options.imports),
        pins(),
        graph(options.imports),
        limitations(options.imports),
    ])
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_stages_and_helpers_reject_what_the_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    for (given, inputs) in [
        (
            Options {
                projects: Some(list(&[])),
                ..Options::default()
            },
            json!({"projects": []}),
        ),
        (
            Options {
                projects: Some(list(&[""])),
                ..Options::default()
            },
            json!({"projects": [""]}),
        ),
        (
            Options {
                projects: Some(list(&["Harbor.xcodeproj", "Harbor"])),
                ..Options::default()
            },
            json!({"projects": ["Harbor.xcodeproj", "Harbor"]}),
        ),
        (
            Options {
                configuration: Some(" ".into()),
                ..Options::default()
            },
            json!({"configuration": " "}),
        ),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(run(empty.path(), json!({}), |_| by_hand(&given)).unwrap_err(), input, "{inputs}");
    }
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": {}});
    let cx = testing::context(empty.path(), definition).with_files(vec![]);
    let given = Options {
        configuration: Some(String::new()),
        ..Options::default()
    };
    let input = format!("{:#}", options(&json!({"inputs": {"configuration": ""}})).unwrap_err());
    assert_eq!(format!("{:#}", read_targets(&cx, &[], &given).unwrap_err()), input);
}

#[test]
fn a_pipeline_made_by_hand_reads_the_projects_as_the_definition_does() {
    let root = harbor();
    for inputs in [
        json!({}),
        json!({"projects": ["./Harbor.xcodeproj/"], "configuration": "Release"}),
        json!({"imports": false, "configuration": "Debug"}),
        json!({"projects": ["Other.xcodeproj"]}),
    ] {
        let declared = run(&root, inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(run(&root, json!({}), |_| by_hand(&given)), declared, "{inputs}");
    }
}
