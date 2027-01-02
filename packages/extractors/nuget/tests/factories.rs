//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, a restore after
//! the trust it requires, before they read or run anything; and a pipeline made by hand from the options the definition
//! gives reads the assets as it does.

use projections_extractor_nuget::{Assets, Options, Pipeline, assets, defaults, extract, graph, import, limitations, options, restore};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, inputs: Value, trusted: bool, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": inputs});
    let cx = match trusted {
        true => testing::trusted(root, definition),
        false => testing::context(root, definition),
    };
    let cx = cx.with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn by_hand(given: Assets) -> Pipeline {
    Pipeline::from(vec![assets(given), graph(), limitations()])
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_stage_and_helpers_reject_what_the_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    let restoring = |projects: Option<&[&str]>, dotnet: &str| Assets::Restore {
        projects: projects.map(list),
        dotnet: dotnet.to_owned(),
    };
    for (given, inputs) in [
        (Assets::Import(list(&[])), json!({"assetsPaths": []})),
        (
            Assets::Import(list(&["obj/project.assets.json", ""])),
            json!({"assetsPaths": ["obj/project.assets.json", ""]}),
        ),
        (restoring(Some(&[]), "dotnet"), json!({"projects": []})),
        (restoring(Some(&[" "]), "dotnet"), json!({"projects": [" "]})),
        (
            restoring(Some(&["src\\App.csproj"]), "dotnet"),
            json!({"projects": ["src\\App.csproj"]}),
        ),
        (
            Assets::Import(list(&["obj\\project.assets.json"])),
            json!({"assetsPaths": ["obj\\project.assets.json"]}),
        ),
        // A revision without projects, which a restore returns early for, checks dotnet first.
        (restoring(None, ""), json!({"dotnet": ""})),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(
            run(empty.path(), json!({}), true, |_| by_hand(given)).unwrap_err(),
            input,
            "{inputs}"
        );
    }
    let input = format!("{:#}", options(&json!({"inputs": {"projects": ["src\\App.csproj"]}})).unwrap_err());
    assert!(
        input.contains("Use / to separate the folders of a declared path, not \\: src\\App.csproj"),
        "{input}"
    );
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": {}});
    let cx = testing::trusted(empty.path(), definition.clone()).with_files(vec![]);
    let input = format!("{:#}", options(&json!({"inputs": {"assetsPaths": []}})).unwrap_err());
    assert_eq!(format!("{:#}", import(&cx, &[]).err().unwrap()), input);
    let input = format!("{:#}", options(&json!({"inputs": {"dotnet": " "}})).unwrap_err());
    assert_eq!(format!("{:#}", restore(&cx, None, " ").err().unwrap()), input);
    // A restore requires trust before it checks anything.
    let untrusted = testing::context(empty.path(), definition).with_files(vec![]);
    let failure = format!("{:#}", restore(&untrusted, Some(&[]), "").err().unwrap());
    assert!(failure.contains("--trust"), "{failure}");
}

#[test]
fn a_restore_requires_trust_before_its_inputs_are_read() {
    let empty = tempfile::tempdir().unwrap();
    let failure = run(empty.path(), json!({"projects": 3}), false, defaults).unwrap_err();
    assert!(failure.contains("--trust"), "{failure}");
}

#[test]
fn a_pipeline_made_by_hand_imports_the_assets_as_the_definition_does() {
    let root = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nuget-dependencies/tests/fixtures/nuget/project.assets.json");
    fs::create_dir_all(root.path().join("obj")).unwrap();
    fs::copy(fixture, root.path().join("obj/project.assets.json")).unwrap();
    for inputs in [
        json!({"assetsPaths": ["./obj//project.assets.json"]}),
        json!({"assetsPaths": ["obj/project.assets.json", "missing/obj/project.assets.json"]}),
    ] {
        let declared = run(root.path(), inputs.clone(), false, defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(run(root.path(), json!({}), true, |_| by_hand(given.assets)), declared, "{inputs}");
    }
}
