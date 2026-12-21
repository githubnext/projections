//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's package conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_swift_packages::{Options, Pipeline, STAGE_GRAPH, STAGE_PINS, Stage, TARGET, defaults, extract, target_id};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The team's layers: a target's name ends in its layer's suffix.
const LAYERS: [(&str, &str); 3] = [("Core", "core"), ("UI", "interface"), ("CLI", "application")];

/// The team's first convention: test targets aren't part of what the package ships.
fn shipped() -> Stage {
    Stage::new("shipped", |dependencies| {
        for package in &mut dependencies.packages {
            package.manifest.targets.retain(|target| target.kind != "test");
        }
        Ok(())
    })
}

/// The team's second convention: each target is in the layer its name's suffix says, drawn as a `layer:` entity of the
/// team's own beside the built-in's `swiftpm:` ones.
fn layers() -> Stage {
    Stage::new("layers", |dependencies| {
        let mut members = Vec::new();
        for package in &dependencies.packages {
            for target in &package.manifest.targets {
                if let Some((_, layer)) = LAYERS.iter().find(|(suffix, _)| target.name.ends_with(suffix)) {
                    members.push((format!("layer:{layer}"), *layer, target_id(package, &target.name)));
                }
            }
        }
        for (id, layer, target) in members {
            if dependencies.entity(&id).is_none() {
                dependencies.add_entity(&id, "layer", layer, json!({}));
            }
            dependencies.link("in-layer", &target, &id);
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_GRAPH, [shipped()]).after(STAGE_GRAPH, [layers()])
}

/// The built-in's Harbor fixture: a package, a local package it depends on, and its `Package.resolved`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../swift-package-dependencies/tests/fixtures")
        .canonicalize()
        .unwrap()
}

fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let root = fixtures();
    let definition = json!({"id": "swift", "extractor": "swift-package-dependencies", "inputs": {"root": "harbor"}});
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
fn a_teams_package_conventions_compose_on_the_default() {
    let built_in = extraction(defaults).unwrap();
    let composed = extraction(compose).unwrap();
    let (entities, relationships) = (items(&composed, "entities"), items(&composed, "relationships"));
    let tests = "swiftpm:.:target:HarborTests";
    assert!(items(&built_in, "entities").contains_key(tests));
    assert!(!entities.contains_key(tests));
    // Everything else the built-in draws is there, unchanged.
    for (id, entity) in items(&built_in, "entities").into_iter().filter(|(id, _)| id != tests) {
        assert_eq!(entities.get(&id), Some(&entity), "{id}");
    }
    for (id, relationship) in items(&built_in, "relationships") {
        if relationship["from"] != tests && relationship["to"] != tests {
            assert_eq!(relationships.get(&id), Some(&relationship), "{id}");
        }
    }
    let layered = |target: &str, layer: &str| {
        relationships
            .values()
            .any(|relationship| relationship["kind"] == "in-layer" && relationship["from"] == target && relationship["to"] == layer)
    };
    assert_eq!(entities["layer:core"]["kind"], "layer");
    assert!(layered("swiftpm:.:target:HarborCore", "layer:core"));
    assert!(layered("swiftpm:.:target:HarborUI", "layer:interface"));
    assert!(layered("swiftpm:.:target:HarborCLI", "layer:application"));
    assert!(
        entities
            .values()
            .filter(|entity| entity["kind"] == TARGET)
            .all(|entity| entity["id"] != tests)
    );
    assert_eq!(composed["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let error = format!(
        "{:#}",
        extraction(|options| defaults(options).without(STAGE_PINS).after(STAGE_PINS, [layers()])).unwrap_err()
    );
    assert!(
        error.contains("a stage after `swift-package-dependencies/pins`, which it doesn't have"),
        "{error}"
    );
    assert!(
        error.contains("swift-package-dependencies/packages, swift-package-dependencies/graph, swift-package-dependencies/limitations"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = format!(
        "{:#}",
        extraction(|options| {
            defaults(options)
                .before(
                    "swift-package-dependencies/packages",
                    [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
                )
                .without(STAGE_PINS)
                .after(STAGE_PINS, [layers()])
        })
        .unwrap_err()
    );
    assert!(
        error.contains("a stage after `swift-package-dependencies/pins`, which it doesn't have"),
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
