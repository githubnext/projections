//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_drizzle::{Options, Pipeline, defaults, entities, extract, files, options, rows, schema};
use projections_extractor_sdk::{Diagnostic, Failed, Summaries, repository_files, testing};
use serde_json::{Value, json};
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "db", "extractor": "drizzle-schema", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(out: Option<&str>, config: Option<&str>) -> Pipeline {
    Pipeline(vec![
        files(out.map(str::to_owned), config.map(str::to_owned)),
        rows(),
        schema(),
        entities(),
    ])
}

#[test]
fn the_files_stage_rejects_what_inputs_out_rejects() {
    let directory = tempfile::tempdir().unwrap();
    let failure = run(directory.path(), by_hand(Some("../elsewhere"), None)).unwrap_err();
    let input = options(&json!({"inputs": {"out": "../elsewhere"}})).unwrap_err();
    assert_eq!(format!("{failure:#}"), format!("{input:#}"));
    // Its summary is the built-in's own words; the folder it names is its first error.
    let failed = Failed::summarized(&failure, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "inputs.out names a folder outside the project: name the migrations folder, relative to the project"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("inputs.out names ../elsewhere, outside the project"))
    );
}

#[test]
fn the_files_stage_reads_the_folder_inputs_out_names() {
    let directory = tempfile::tempdir().unwrap();
    let options = Options {
        out: Some("drizzle".into()),
        config: None,
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    for out in ["./drizzle", "drizzle/", "drizzle"] {
        assert_eq!(run(directory.path(), by_hand(Some(out), None)).unwrap(), built_in, "{out}");
    }
}
