//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read.

use projections_extractor_mix::{Options, Pipeline, defaults, extract, graph_stage, lockfile, options, projects};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn extraction(root: &Path, pipeline: Pipeline) -> Value {
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap()
}

#[test]
fn the_projects_stage_normalizes_its_root_as_inputs_root_is() {
    let directory = tempfile::tempdir().unwrap();
    let project = directory.path().join("apps/ledger");
    fs::create_dir_all(&project).unwrap();
    let manifest = "defmodule Ledger.MixProject do\n  def project do\n    [app: :ledger, version: \"0.1.0\", deps: [{:jason, \"~> 1.4\"}]]\n  end\nend\n";
    fs::write(project.join("mix.exs"), manifest).unwrap();
    let lock = "%{\n  \"jason\": {:hex, :jason, \"1.4.4\", \"a\", [:mix], [], \"hexpm\", \"b\"},\n}\n";
    fs::write(project.join("mix.lock"), lock).unwrap();
    let options = Options {
        root: "apps/ledger".into(),
    };
    let built_in = extraction(directory.path(), defaults(&options));
    assert_eq!(built_in["presence"], "present", "{built_in}");
    for root in ["./apps/ledger", "apps/./ledger/", "apps/ledger"] {
        let by_hand = Pipeline::from(vec![projects(root.into()), lockfile(), graph_stage()]);
        assert_eq!(extraction(directory.path(), by_hand), built_in, "{root}");
    }
}

#[test]
fn the_projects_stage_rejects_what_inputs_root_rejects() {
    let directory = tempfile::tempdir().unwrap();
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {}});
    for root in ["", " ", "../elsewhere", "apps/\0ledger"] {
        let cx = testing::context(directory.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![projects(root.into()), lockfile(), graph_stage()]);
        let failure = extract(&cx, |_| by_hand).expect_err(root);
        let input = options(&json!({"inputs": {"root": root}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{root:?}");
    }
}
