//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's dependency conventions composed on
//! top of the built-in's default composition, through the public library alone, without changing the built-in. Its
//! stages are the example the README's "Extending" section shows.

use projections_extractor_nuget::{Options, PACKAGE, Pipeline, STAGE_GRAPH, Stage, defaults, extract, project_id};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// The team's own package prefix: the packages its internal feed publishes, each owned by the team its next segment
/// names.
const OWN_PREFIX: &str = "Example.";

/// The team's first convention: its test projects (`*.Tests`) aren't part of what it ships, so they aren't drawn.
fn shipped() -> Stage {
    Stage::new("shipped", |dependencies| {
        dependencies
            .projects
            .retain(|project| !project.name().is_ok_and(|name| name.ends_with(".Tests")));
        Ok(())
    })
}

/// The team's second convention: a package of its own (`Example.Client`) is owned by the team its name's next segment
/// names (`client`), which the graph shows owning each target's resolution of it.
fn owners() -> Stage {
    Stage::new("owners", |dependencies| {
        let owned: Vec<(String, String)> = dependencies
            .entities
            .iter()
            .filter(|entity| entity["kind"] == PACKAGE)
            .filter_map(|entity| {
                let team = entity["label"]
                    .as_str()?
                    .strip_prefix(OWN_PREFIX)?
                    .split('.')
                    .next()?
                    .to_lowercase();
                Some((team, entity["id"].as_str()?.to_owned()))
            })
            .collect();
        for (team, package) in owned {
            let id = format!("team:{team}");
            if dependencies.entities.iter().all(|entity| entity["id"] != id.as_str()) {
                dependencies.add_entity(&id, "team", &team, json!({}));
            }
            dependencies.link("owns", &id, &package);
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_GRAPH, [shipped()]).after(STAGE_GRAPH, [owners()])
}

/// The fixture's assets, recorded for the project at `path` named `name`.
fn assets(path: &str, name: &str) -> String {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nuget-dependencies/tests/fixtures/nuget/project.assets.json");
    let mut assets: Value = serde_json::from_str(&fs::read_to_string(fixture).unwrap()).unwrap();
    assets["project"]["restore"]["projectName"] = json!(name);
    assets["project"]["restore"]["projectPath"] = json!(format!("/srv/ci/checkout/{path}"));
    assets.to_string()
}

/// The extraction `pipeline` make of a revision with the `Web` project and its `Web.Tests`, imported.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    for (path, name) in [("Web/Web.csproj", "Web"), ("Web.Tests/Web.Tests.csproj", "Web.Tests")] {
        let directory = root.join(Path::new(path).parent().unwrap());
        fs::create_dir_all(directory.join("obj")).unwrap();
        fs::write(root.join(path), "<Project />").unwrap();
        fs::write(directory.join("obj/project.assets.json"), assets(path, name)).unwrap();
    }
    let inputs = json!({"assetsPaths": ["Web/obj/project.assets.json", "Web.Tests/obj/project.assets.json"]});
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": inputs});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

/// The items of `kind` by ID.
fn items(extraction: &Value, kind: &str) -> Map<String, Value> {
    extraction[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_str().unwrap().to_owned(), item.clone()))
        .collect()
}

#[test]
fn a_teams_conventions_compose_on_top_of_the_built_in() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);
    let tests = project_id("Web.Tests/Web.Tests.csproj");
    assert!(items(&built_in, "entities").contains_key(&tests), "{built_in}");
    // The test project and what it resolves are left out; everything else the built-in draws is there, unchanged.
    let (extended_entities, extended_relationships) = (items(&extended, "entities"), items(&extended, "relationships"));
    let of_tests = |id: &str| id.contains("Web.Tests");
    for (kind, extended_items) in [("entities", &extended_entities), ("relationships", &extended_relationships)] {
        for (id, item) in items(&built_in, kind) {
            if of_tests(&id) {
                assert!(!extended_items.contains_key(&id), "{id} is left out");
            } else {
                assert_eq!(extended_items.get(&id), Some(&item), "{id} is unchanged");
            }
        }
    }
    // Each team owns each target's resolution of its packages, under IDs of the extension's own.
    let teams: Vec<&str> = extended_entities
        .values()
        .filter(|entity| entity["kind"] == "team")
        .map(|entity| entity["id"].as_str().unwrap())
        .collect();
    assert_eq!(teams, ["team:client", "team:core"]);
    let owned = extended_relationships
        .values()
        .filter(|relationship| relationship["kind"] == "owns" && relationship["from"] == "team:client")
        .count();
    assert_eq!(owned, 3, "Example.Client in each of Web's three targets");
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_that_names_a_missing_stage_fails_naming_the_stages_it_has() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": ["obj/project.assets.json"]}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = testing::extract(&cx, |cx| extract(cx, |options| defaults(options).after("packages", [shipped()])))
        .unwrap_err()
        .to_string();
    assert!(error.contains("`packages`"), "{error}");
    assert!(
        error.contains("nuget-dependencies/assets, nuget-dependencies/graph, nuget-dependencies/limitations"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": ["obj/project.assets.json"]}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = testing::extract(&cx, |cx| {
        extract(cx, |options| {
            defaults(options)
                .before(
                    "nuget-dependencies/assets",
                    [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
                )
                .after("packages", [shipped()])
        })
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `packages`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "nuget", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": ["obj/project.assets.json"]}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = testing::extract(&cx, |cx| extract(cx, |_| composition())).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
