//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stage is the
//! example the README's "Extending" section shows.
//!
//! The crate is `tests/fixtures/conventions`, read from the rustdoc JSON nightly-2026-09-17 wrote for it
//! (`tests/fixtures/conventions.json`), so the test needs no toolchain.

use projections_extractor_rust_api::{Api, Options, Pipeline, STAGE_DECLARATIONS, Stage, defaults, extract};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::path::Path;

/// Whether the item an entity is drawn from is marked unstable: its documentation starts with `**Unstable:**`.
fn unstable(api: &Api, entity: &Value) -> bool {
    let docs = entity["id"]
        .as_str()
        .and_then(|id| api.item(id))
        .and_then(|item| item["docs"].as_str());
    docs.is_some_and(|docs| docs.starts_with("**Unstable:**"))
}

/// The team's convention: API it marks unstable isn't part of its compatibility promise, so it stays out of review.
fn stable_only() -> Stage {
    Stage::new("stable-only", |api| {
        api.retain(|api, entity| !unstable(api, entity));
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_DECLARATIONS, [stable_only()])
}

fn collect(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap();
    let definition = json!({"id": "api", "extractor": "rust-public-api", "inputs": {"rustdocJson": "conventions.json"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

fn ids(extraction: &Value) -> Vec<&str> {
    let entities = extraction["entities"].as_array().unwrap();
    entities.iter().map(|entity| entity["id"].as_str().unwrap()).collect()
}

#[test]
fn a_teams_convention_composes_on_the_built_in() {
    let built_in = collect(defaults).unwrap();
    let hidden = [
        "rust:queue_client::priorities",
        "rust:queue_client::priorities::Priority",
        "rust:queue_client::priorities::Priority::Low",
        "rust:queue_client::priorities::Priority::High",
        "rust:queue_client::priorities::DEFAULT",
        "rust:queue_client::Connection::send_batch",
    ];
    for id in hidden {
        assert!(ids(&built_in).contains(&id), "the built-in shows {id}: {:?}", ids(&built_in));
    }

    let extended = collect(compose).unwrap();
    for id in hidden {
        assert!(!ids(&extended).contains(&id), "{id} is hidden: {:?}", ids(&extended));
    }
    for relationship in extended["relationships"].as_array().unwrap() {
        for end in ["from", "to"] {
            let id = relationship[end].as_str().unwrap();
            assert!(ids(&extended).contains(&id), "{relationship} ends at a declaration it shows");
        }
    }
    // Everything else is the built-in's, as it draws it, the deprecated type too: all but the unstable module and
    // method and what they contain (the enumeration's implementations too).
    let unstable = |id: &str| id.starts_with("rust:queue_client::priorities") || id == "rust:queue_client::Connection::send_batch";
    let shown: Vec<&Value> = built_in["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| !unstable(entity["id"].as_str().unwrap()))
        .collect();
    let kept: Vec<&Value> = extended["entities"].as_array().unwrap().iter().collect();
    assert_eq!(kept, shown);
    assert!(ids(&extended).contains(&"rust:queue_client::Connection::send"));
    assert!(ids(&extended).contains(&"rust:queue_client::LegacyConnection"));
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

/// [`Api::item`] is the rustdoc item an entity is drawn from, with what the extraction doesn't carry.
#[test]
fn an_entitys_rustdoc_item_is_the_items_own() {
    let deprecation = Stage::new("deprecation", |api| {
        let item = api.item("rust:queue_client::LegacyConnection").expect("LegacyConnection's item");
        anyhow::ensure!(item["deprecation"]["note"] == "use `Connection`", "{item}");
        anyhow::ensure!(api.item("rust:queue_client::Missing").is_none(), "an unknown entity has no item");
        Ok(())
    });
    collect(|options| defaults(options).after(STAGE_DECLARATIONS, [deprecation])).unwrap();
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let error = collect(|options| defaults(options).after("items", [stable_only()])).unwrap_err();
    assert!(
        format!("{error:#}")
            .contains("a stage after `items`, which it doesn't have; its stages are rust-public-api/rustdoc, rust-public-api/declarations"),
        "{error:#}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = collect(|options| {
        defaults(options)
            .before(
                "rust-public-api/rustdoc",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("items", [stable_only()])
    })
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage after `items`, which it doesn't have"),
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
    let error = format!("{:#}", collect(|_| composition()).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
