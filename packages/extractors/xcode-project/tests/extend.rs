//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are the
//! example the README's "Extending" section shows.

use projections_extractor_sdk::{key, repository_files, testing};
use projections_extractor_xcode_project::{Options, Pipeline, STAGE_GRAPH, STAGE_TARGETS, Stage, defaults, extract};
use serde_json::{Map, Value, json};
use std::path::Path;

/// The product types of test bundles.
const TEST_BUNDLES: [&str; 2] = ["bundle.unit-test", "bundle.ui-testing"];
/// The suffix of a feature's framework: `HarborKit` is the `Harbor` feature's.
const FEATURE_SUFFIX: &str = "Kit";
/// Where the team's own Swift packages are published, beside the local ones in its repository.
const OUR_PACKAGES: &str = "https://github.com/harbor-co/";

/// Test bundles aren't drawn: the team's reviews are about what ships.
fn without_tests() -> Stage {
    Stage::new("without-tests", |xcode| {
        xcode.targets.retain(|target| !TEST_BUNDLES.contains(&target.kind.as_str()));
        Ok(())
    })
}

/// Each `<Feature>Kit` framework names the feature it implements.
fn features() -> Stage {
    Stage::new("features", |xcode| {
        for target in &mut xcode.targets {
            if let Some(feature) = target.name.strip_suffix(FEATURE_SUFFIX).filter(|feature| !feature.is_empty()) {
                target.data.insert("feature".into(), feature.into());
            }
        }
        Ok(())
    })
}

/// Whether the package entity `data` describes is one of the team's own: local, or published under its organization.
fn internal(data: &Value) -> bool {
    data["source"] == "local" || data["location"].as_str().is_some_and(|location| location.starts_with(OUR_PACKAGES))
}

/// The team's own Swift packages are marked internal.
fn ours() -> Stage {
    Stage::new("ours", |xcode| {
        for entity in &mut xcode.graph.entities {
            if entity["kind"] == "external-package" && internal(&entity["data"]) {
                entity["data"]["internal"] = json!(true);
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options)
        .after(STAGE_TARGETS, [without_tests(), features()])
        .after(STAGE_GRAPH, [ours()])
}

/// The extraction `pipeline` make of the Harbor app, the built-in's fixture.
fn collect(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../xcode-modules/tests/fixtures/harbor-app")
        .canonicalize()
        .unwrap();
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

fn by_id(extraction: &Value, field: &str) -> Map<String, Value> {
    extraction[field]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_str().unwrap().to_owned(), item.clone()))
        .collect()
}

fn target(name: &str) -> String {
    key(&["xcode", "Harbor.xcodeproj", "target", name])
}

#[test]
fn a_teams_conventions_compose_on_the_built_in() {
    let built_in = collect(defaults).unwrap();
    let extended = collect(compose).unwrap();
    let (entities, relationships) = (by_id(&extended, "entities"), by_id(&extended, "relationships"));

    // The test bundle, and what it depends on and imports, are left out.
    let tests = target("HarborTests");
    assert!(by_id(&built_in, "entities").contains_key(&tests));
    assert!(!entities.contains_key(&tests), "{:?}", entities.keys());
    assert!(relationships.values().all(|relationship| relationship["from"] != tests.as_str()));
    // The feature framework names its feature; the app doesn't.
    assert_eq!(entities[&target("HarborKit")]["data"]["feature"], "Harbor");
    assert_eq!(entities[&target("Harbor")]["data"].get("feature"), None);
    // The team's local package is marked; a third-party one isn't.
    assert_eq!(entities["swiftpm:package:telemetry"]["data"]["internal"], true);
    assert_eq!(entities["swiftpm:package:swift-collections"]["data"].get("internal"), None);

    // Everything else is the built-in's, as it draws it, but for the marks.
    let kept = |relationship: &Value| relationship["from"] != tests.as_str();
    for (id, entity) in by_id(&built_in, "entities").into_iter().filter(|(id, _)| *id != tests) {
        let mut expected = entity.clone();
        if id == target("HarborKit") {
            expected["data"]["feature"] = json!("Harbor");
        }
        if entity["kind"] == "external-package" && internal(&entity["data"]) {
            expected["data"]["internal"] = json!(true);
        }
        assert_eq!(entities.get(&id), Some(&expected), "{id}");
    }
    assert_eq!(entities.len(), by_id(&built_in, "entities").len() - 1);
    let built_in_relationships = by_id(&built_in, "relationships");
    for (id, relationship) in built_in_relationships.iter().filter(|(_, r)| kept(r)) {
        assert_eq!(relationships.get(id), Some(relationship), "{id}");
    }
    assert_eq!(relationships.len(), built_in_relationships.values().filter(|r| kept(r)).count());
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn leaving_out_a_target_another_depends_on_leaves_out_what_points_to_it() {
    let without_kit = Stage::new("without-kit", |xcode| {
        xcode.targets.retain(|target| target.name != "HarborKit");
        Ok(())
    });
    let extended = collect(|options| defaults(options).after(STAGE_TARGETS, [without_kit])).unwrap();
    let kit = target("HarborKit");
    assert!(!by_id(&extended, "entities").contains_key(&kit));
    for relationship in by_id(&extended, "relationships").values() {
        assert!(
            relationship["from"] != kit.as_str() && relationship["to"] != kit.as_str(),
            "{relationship}"
        );
    }
    // Harbor still draws its other relationships.
    assert!(
        by_id(&extended, "relationships")
            .values()
            .any(|relationship| relationship["from"] == target("Harbor").as_str())
    );
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let error = collect(|options| defaults(options).after("schemes", [ours()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `schemes`")
            && error.contains(
                "xcode-modules/projects, xcode-modules/targets, xcode-modules/pins, xcode-modules/graph, xcode-modules/limitations"
            ),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = collect(|options| {
        defaults(options)
            .before(
                "xcode-modules/projects",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("schemes", [ours()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `schemes`, which it doesn't have"), "{error}");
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
    let error = collect(|_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn what_an_earlier_stage_puts_in_a_target_s_data_is_written_as_it_put_it() {
    // A team's stage: data in the form `numbers::parse` gives, an integer past 64 bits and a string with the mark.
    let downloads = Stage::new("acme/downloads", |xcode| {
        for target in &mut xcode.targets {
            let data = projections_extractor_sdk::numbers::parse(r#"{"downloads": 18446744073709551616, "tag": "\uE0001"}"#)?;
            target.data.extend(data.as_object().unwrap().clone());
        }
        Ok(())
    });
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../xcode-modules/tests/fixtures/harbor-app")
        .canonicalize()
        .unwrap();
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": {}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    let extraction = extract(&cx, |options| defaults(options).after(STAGE_TARGETS, [downloads])).unwrap();
    let extraction = cx.finish(extraction).unwrap();
    let harbor = &by_id(&extraction, "entities")[&target("Harbor")];
    assert_eq!(
        harbor["data"]["downloads"],
        json!({"exactNumber": "18446744073709551616"}),
        "{harbor}"
    );
    assert_eq!(harbor["data"]["tag"], "\u{E000}1", "{harbor}");
}
