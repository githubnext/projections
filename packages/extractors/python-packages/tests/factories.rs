//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read,
//! and rejects what they reject.

use projections_extractor_python_packages::{
    Options, Pipeline, defaults, extract, graph_stage, lockfile, options, projects_stage, requirement_files,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "python", "extractor": "python-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(root: &str, requirements: Option<&[&str]>) -> Pipeline {
    let requirements = requirements.map(|names| names.iter().map(|name| (*name).to_owned()).collect());
    Pipeline::from(vec![projects_stage(root.into(), None, requirements), lockfile(), graph_stage()])
}

#[test]
fn the_projects_stage_normalizes_its_root_and_requirements_as_the_inputs_are() {
    let directory = tempfile::tempdir().unwrap();
    let project = directory.path().join("apps/shop");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("pyproject.toml"), "[project]\nname = \"shop\"\nversion = \"1.0.0\"\n").unwrap();
    fs::write(project.join("pinned.txt"), "requests==2.32.3\n").unwrap();
    let options = Options {
        root: "apps/shop".into(),
        requirements: Some(vec!["pinned.txt".into()]),
        ..Options::default()
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert!(built_in.to_string().contains("requests"), "{built_in}");
    for (root, requirement) in [
        ("./apps/shop", "./pinned.txt"),
        ("apps/./shop/", "pinned.txt"),
        ("apps/shop", "./pinned.txt"),
    ] {
        assert_eq!(
            run(directory.path(), by_hand(root, Some(&[requirement]))).unwrap(),
            built_in,
            "{root} {requirement}"
        );
    }
}

#[test]
fn the_projects_stage_rejects_what_the_inputs_reject() {
    let directory = tempfile::tempdir().unwrap();
    for (root, requirements, inputs) in [
        ("", None, json!({"root": ""})),
        ("../elsewhere", None, json!({"root": "../elsewhere"})),
        (".", Some(&[""][..]), json!({"requirements": [""]})),
        (
            ".",
            Some(&["a.txt", "../x.txt", " "][..]),
            json!({"requirements": ["a.txt", "../x.txt", " "]}),
        ),
        (
            "nope",
            Some(&["../x.txt"][..]),
            json!({"root": "nope", "requirements": ["../x.txt"]}),
        ),
        // A declared path separates its folders with `/` alone.
        ("pkg\\tools", None, json!({"root": "pkg\\tools"})),
        (".", Some(&["reqs\\*.txt"][..]), json!({"requirements": ["reqs\\*.txt"]})),
    ] {
        let failure = run(directory.path(), by_hand(root, requirements)).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

/// A root the definition declares with a `\` is refused, on every system, even where the revision lists a folder of
/// that name (as POSIX allows).
#[cfg(unix)]
#[test]
fn a_declared_root_with_a_backslash_is_refused_even_where_one_is_listed() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(directory.path().join("pkg\\tools")).unwrap();
    std::fs::write(directory.path().join("pkg\\tools/pyproject.toml"), "[project]\nname = \"tools\"\n").unwrap();
    let failure = run(directory.path(), by_hand("pkg\\tools", None)).unwrap_err();
    assert!(
        format!("{failure:#}").contains("Use / to separate the folders of a declared path, not \\: pkg\\tools"),
        "{failure:#}"
    );
}

#[test]
fn requirement_files_rejects_what_inputs_requirements_rejects() {
    let files = vec!["requirements.txt".to_owned()];
    for requested in [vec![""], vec![" "], vec!["requirements.txt", "../x.txt"]] {
        let given: Vec<String> = requested.iter().map(|name| (*name).to_owned()).collect();
        let failure = requirement_files(Some(&given), &files, "").expect_err(&format!("{requested:?}"));
        let input = options(&json!({"inputs": {"requirements": requested}})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{requested:?}");
    }
}
