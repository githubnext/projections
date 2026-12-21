//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's ownership convention composed on
//! top of the built-in's default composition, through the public library alone, without changing the built-in. Its
//! stage is the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_terraform_plan::{Options, Pipeline, STAGE_GRAPH, Stage, defaults, extract};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// The team's convention: a resource's `team` tag names the team that owns it, shown as its owner.
fn owners() -> Stage {
    Stage::new("owners", |database| {
        for entity in &mut database.entities {
            if let Some(team) = entity["data"]["values"]["tags"]["team"].as_str().map(str::to_owned) {
                entity["data"]["owner"] = json!(team);
            }
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_GRAPH, [owners()])
}

/// The AWS fixture's plan, with the API instances tagged as the checkout team's.
fn plan() -> Value {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../terraform-infrastructure/tests/fixtures/aws/head.plan.json");
    let mut plan: Value = serde_json::from_str(&fs::read_to_string(fixture).unwrap()).unwrap();
    let api = |item: &Value| {
        item["address"]
            .as_str()
            .is_some_and(|address| address.starts_with("aws_instance.api"))
    };
    for resource in plan["planned_values"]["root_module"]["resources"].as_array_mut().unwrap() {
        if api(resource) {
            resource["values"]["tags"]["team"] = json!("checkout");
        }
    }
    for change in plan["resource_changes"].as_array_mut().unwrap() {
        if api(change) {
            change["change"]["after"]["tags"]["team"] = json!("checkout");
        }
    }
    plan
}

/// The extraction `pipeline` make of the plan.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("plan.json"), plan().to_string()).unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

/// The entities by ID.
fn entities(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_ownership_convention_composes_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    let owned: Vec<(String, Value)> = entities(&extended)
        .into_iter()
        .filter_map(|(id, entity)| entity["data"].get("owner").cloned().map(|owner| (id, owner)))
        .collect();
    assert_eq!(
        owned,
        [
            ("aws_instance.api[0]".to_owned(), json!("checkout")),
            ("aws_instance.api[1]".to_owned(), json!("checkout")),
        ]
    );

    // Everything else is as the built-in draws it: the same entities and relationships, the tag itself included.
    let mut stripped = extended.clone();
    for entity in stripped["entities"].as_array_mut().unwrap() {
        entity["data"].as_object_mut().unwrap().remove("owner");
    }
    assert_eq!(stripped, built_in);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("resources", [owners()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `resources`") && error.contains("terraform-infrastructure/plan, terraform-infrastructure/graph"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "terraform-infrastructure/plan",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("resources", [owners()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `resources`, which it doesn't have"), "{error}");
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
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
