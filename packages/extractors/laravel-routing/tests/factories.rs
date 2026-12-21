//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_laravel_routing::{Options, Pipeline, applications, defaults, entities_stage, extract, options, read};
use projections_extractor_sdk::{Diagnostic, Failed, Summaries, repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "routes", "extractor": "laravel-routes", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(application: Option<&str>) -> Pipeline {
    Pipeline::from(vec![applications(application.map(str::to_owned)), read(), entities_stage()])
}

#[test]
fn the_applications_stage_normalizes_its_directory_as_inputs_application_is() {
    let directory = tempfile::tempdir().unwrap();
    for application in ["v1", "v2"] {
        let routes = directory.path().join(application).join("routes");
        fs::create_dir_all(&routes).unwrap();
        let route = format!("<?php\n\nuse Illuminate\\Support\\Facades\\Route;\n\nRoute::get('/{application}', fn () => 'ok');\n");
        fs::write(routes.join("web.php"), route).unwrap();
    }
    let options = Options {
        application: Some("v2".into()),
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert!(built_in.to_string().contains("/v2"), "{built_in}");
    assert!(!built_in.to_string().contains("/v1"), "{built_in}");
    for application in ["./v2/", "v2/", "/v2"] {
        assert_eq!(
            run(directory.path(), by_hand(Some(application))).unwrap(),
            built_in,
            "{application}"
        );
    }
}

#[test]
fn the_applications_stage_rejects_what_inputs_application_rejects() {
    let directory = tempfile::tempdir().unwrap();
    let failure = run(directory.path(), by_hand(Some(""))).unwrap_err();
    let input = options(&json!({"inputs": {"application": ""}})).unwrap_err();
    assert_eq!(format!("{failure:#}"), format!("{input:#}"));
    // It fails in the built-in's own words, the input's problem its first error.
    let failed = Failed::summarized(&failure, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "inputs.application isn't a directory: set it to the Laravel application's directory, relative to the repository's root"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("inputs.application must be a nonempty string without NULs"))
    );
}
