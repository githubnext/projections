//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stage is the
//! example the README's "Extending" section shows.

use projections_extractor_node_workspace::{Options, Pipeline, STAGE_GRAPH, Stage, defaults, extract};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;

const FILES: [(&str, &str); 4] = [
    ("package.json", r#"{"name": "shop", "private": true, "workspaces": ["packages/*"]}"#),
    (
        "packages/orders/package.json",
        r#"{"name": "@shop/orders", "version": "1.0.0", "shop": {"layer": "domain"}, "dependencies": {"@shop/money": "*"}}"#,
    ),
    (
        "packages/money/package.json",
        r#"{"name": "@shop/money", "version": "1.0.0", "shop": {"layer": "kernel"}}"#,
    ),
    (
        "packages/web/package.json",
        r#"{"name": "@shop/web", "version": "1.0.0", "dependencies": {"@shop/orders": "*"}}"#,
    ),
];

/// The team records each package's architectural layer in its manifest, under `shop.layer`: the convention draws it.
fn layers() -> Stage {
    Stage::new("layers", |dependencies| {
        let mut layers = Vec::new();
        for entity in &dependencies.entities {
            let Some(id) = entity["id"].as_str() else { continue };
            if let Some(layer) = dependencies
                .package(id)
                .and_then(|package| package.manifest["shop"]["layer"].as_str())
            {
                layers.push((id.to_owned(), layer.to_owned()));
            }
        }
        for (id, layer) in layers {
            if let Some(entity) = dependencies.entities.iter_mut().find(|entity| entity["id"] == id.as_str()) {
                entity["data"]["layer"] = json!(layer);
            }
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).after(STAGE_GRAPH, [layers()])
}

fn collect(pipeline: Pipeline) -> anyhow::Result<Value> {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in FILES {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let root = root.path().canonicalize().unwrap();
    let definition = json!({"id": "dependencies", "extractor": "workspace-dependencies", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn entity<'a>(extraction: &'a Value, label: &str) -> &'a Value {
    let entities = extraction["entities"].as_array().unwrap();
    entities
        .iter()
        .find(|entity| entity["label"] == label)
        .unwrap_or_else(|| panic!("no {label} in {entities:?}"))
}

#[test]
fn a_teams_convention_composes_on_the_built_in() {
    let built_in = collect(defaults(&Options::default())).unwrap();
    let extended = collect(compose()).unwrap();
    for (label, layer) in [("@shop/orders", "domain"), ("@shop/money", "kernel")] {
        assert!(entity(&built_in, label)["data"].get("layer").is_none());
        let mut drawn = entity(&extended, label).clone();
        assert_eq!(drawn["data"]["layer"], layer);
        // Everything else the built-in draws of the package is kept.
        drawn["data"].as_object_mut().unwrap().remove("layer");
        assert_eq!(&drawn, entity(&built_in, label));
    }
    // A package without the field, and the root, are the built-in's, and so is the graph between them.
    for label in ["@shop/web", "shop"] {
        assert_eq!(entity(&extended, label), entity(&built_in, label));
    }
    assert_eq!(extended["relationships"], built_in["relationships"]);
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let error = collect(defaults(&Options::default()).before("resolve", [layers()])).unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `resolve`, which it doesn't have; its stages are workspace-dependencies/workspace, workspace-dependencies/lockfile, workspace-dependencies/graph"),
        "{error:#}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = collect(
        defaults(&Options::default())
            .before(
                "workspace-dependencies/workspace",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("resolve", [layers()]),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `resolve`, which it doesn't have"),
        "{error:#}"
    );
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
    let error = format!("{:#}", collect(composition()).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
