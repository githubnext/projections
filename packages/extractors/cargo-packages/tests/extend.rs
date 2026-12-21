//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's dependency conventions composed on
//! top of the built-in's default composition, through the public library alone, without changing the built-in. Its
//! stages are the example the README's "Extending" section shows.

use projections_extractor_cargo_packages::{Options, PACKAGE, Pipeline, STAGE_GRAPH, STAGE_PACKAGES, Stage, defaults, extract};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};

/// The team's own registry, which its shared crates are published to.
const HOUSE: &str = "sparse+https://crates.acme.example/";

/// The team's first convention: the workspace's `xtask` crate builds it, and isn't part of what it ships.
fn shipped() -> Stage {
    Stage::new("shipped", |dependencies| {
        dependencies.packages.retain(|package| package.name != "xtask");
        Ok(())
    })
}

/// The team's second convention: a crate from its own registry is its own, drawn as published by a `registry:` entity of
/// the team's beside the built-in's `cargo:` ones.
fn house() -> Stage {
    Stage::new("house", |dependencies| {
        let ours: Vec<String> = dependencies
            .packages
            .iter()
            .filter(|package| package.source.strip_prefix("registry+").unwrap_or(&package.source) == HOUSE)
            .map(|package| package.id.clone())
            .collect();
        if !ours.is_empty() {
            dependencies.add_entity("registry:acme", "registry", "acme", json!({"url": HOUSE}));
        }
        for id in ours {
            if let Some(entity) = dependencies.entity(&id) {
                entity["data"]["house"] = json!(true);
            }
            dependencies.link("publishes", "registry:acme", &id);
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_GRAPH, [shipped()]).after(STAGE_GRAPH, [house()])
}

/// The metadata of a workspace with an application, an `xtask` crate, a crate from the team's registry and one from
/// crates.io.
fn metadata() -> Value {
    let crates = "registry+https://github.com/rust-lang/crates.io-index";
    let package = |name: &str, version: &str, source: Option<&str>| {
        let id = match source {
            Some(source) => format!("{source}#{name}@{version}"),
            None => format!("path+file:///w/{name}#{version}"),
        };
        (
            id.clone(),
            json!({"id": id, "name": name, "version": version, "source": source, "manifest_path": format!("/w/{name}/Cargo.toml")}),
        )
    };
    let (app, app_package) = package("app", "0.1.0", None);
    let (xtask, xtask_package) = package("xtask", "0.1.0", None);
    let (ledger, ledger_package) = package("acme-ledger", "2.3.0", Some(HOUSE));
    let (clap, clap_package) = package("clap", "4.5.0", Some(crates));
    let dependency = |to: &str, name: &str| json!({"name": name, "pkg": to, "dep_kinds": [{"kind": null, "target": null}]});
    json!({
        "version": 1,
        "workspace_root": "/w",
        "workspace_members": [app, xtask],
        "packages": [app_package, xtask_package, ledger_package, clap_package],
        "resolve": {"nodes": [
            {"id": app, "deps": [dependency(&ledger, "acme_ledger"), dependency(&clap, "clap")]},
            {"id": xtask, "deps": [dependency(&clap, "clap"), dependency(&app, "app")]},
            {"id": ledger, "deps": []},
            {"id": clap, "deps": []},
        ]}
    })
}

fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    std::fs::write(root.join("metadata.json"), metadata().to_string()).unwrap();
    let definition = json!({"id": "deps", "extractor": "cargo-dependencies", "inputs": {"metadataPath": "metadata.json"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

/// The extraction's entities or relationships, by ID.
fn items(extraction: &Value, kind: &str) -> Map<String, Value> {
    extraction[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_str().unwrap().to_owned(), item.clone()))
        .collect()
}

#[test]
fn a_teams_dependency_conventions_compose_on_the_default() {
    let built_in = extraction(defaults).unwrap();
    let composed = extraction(compose).unwrap();
    let (entities, relationships) = (items(&composed, "entities"), items(&composed, "relationships"));
    let (xtask, ledger) = (
        "cargo:xtask:local",
        "cargo:acme-ledger:sparse%2Bhttps%3A%2F%2Fcrates.acme.example%2F@2",
    );
    assert!(items(&built_in, "entities").contains_key(xtask));
    assert!(!entities.contains_key(xtask));
    // Everything else the built-in draws is there, unchanged, beside what the convention marks.
    for (id, entity) in items(&built_in, "entities").into_iter().filter(|(id, _)| id != xtask) {
        let mut drawn = entities[&id].clone();
        if id == ledger {
            assert_eq!(drawn["data"]["house"], true);
            drawn["data"].as_object_mut().unwrap().remove("house");
        }
        assert_eq!(drawn, entity, "{id}");
    }
    for (id, relationship) in items(&built_in, "relationships") {
        if relationship["from"] == xtask || relationship["to"] == xtask {
            assert!(!relationships.contains_key(&id), "{id}");
        } else {
            assert_eq!(relationships.get(&id), Some(&relationship), "{id}");
        }
    }
    assert_eq!(entities["registry:acme"]["kind"], "registry");
    assert!(
        relationships
            .values()
            .any(|relationship| relationship["kind"] == "publishes" && relationship["to"] == ledger)
    );
    assert_eq!(entities.values().filter(|entity| entity["kind"] == PACKAGE).count(), 3);
    assert_eq!(composed["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let error = format!(
        "{:#}",
        extraction(|options| defaults(options).without(STAGE_PACKAGES).after(STAGE_PACKAGES, [house()])).unwrap_err()
    );
    assert!(
        error.contains("a stage after `cargo-dependencies/packages`, which it doesn't have"),
        "{error}"
    );
    assert!(error.contains("cargo-dependencies/metadata, cargo-dependencies/graph"), "{error}");
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = format!(
        "{:#}",
        extraction(|options| {
            defaults(options)
                .before(
                    "cargo-dependencies/metadata",
                    [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
                )
                .without(STAGE_PACKAGES)
                .after(STAGE_PACKAGES, [house()])
        })
        .unwrap_err()
    );
    assert!(
        error.contains("a stage after `cargo-dependencies/packages`, which it doesn't have"),
        "{error}"
    );
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = |options: &Options| {
        defaults(options)
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition(&Options::default()).check().unwrap_err());
    let error = format!("{:#}", extraction(composition).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
