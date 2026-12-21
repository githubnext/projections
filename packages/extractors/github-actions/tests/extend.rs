//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stage is the
//! example the README's "Extending" section shows.

use projections_extractor_github_actions::{Options, Pipeline, STAGE_JOBS, Stage, defaults, extract};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};
use std::fs;

const WORKFLOW: &str = "name: Release
on:
  push:
    branches: [main]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: make
  staging:
    needs: build
    uses: shop/platform/.github/workflows/deploy.yml@v3
    with:
      environment: staging
  production:
    needs: staging
    uses: shop/platform/.github/workflows/deploy.yml@v3
    with:
      environment: production
";

/// The team's shared deploy workflow takes its environment as an input, so the job calling it declares none of its
/// own: the convention records it, and says what the job does in its label.
fn deploys() -> Stage {
    Stage::new("deploys", |workflow| {
        for job in &mut workflow.jobs {
            let calls_deploy = job
                .uses()
                .is_some_and(|uses| uses.starts_with("shop/platform/.github/workflows/deploy.yml@"));
            let Some(environment) = job.with("environment").and_then(Value::as_str).map(str::to_owned) else {
                continue;
            };
            if calls_deploy {
                job.label = format!("Deploy to {environment}");
                job.data.insert("environment".to_owned(), json!(environment));
            }
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_JOBS, [deploys()])
}

fn collect(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(".github/workflows/release.yml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, WORKFLOW).unwrap();
    let root = root.path().canonicalize().unwrap();
    let definition = json!({"id": "jobs", "extractor": "github-actions-jobs", "inputs": {"workflowPath": ".github/workflows/release.yml"}});
    testing::extract(&testing::context(&root, definition), |cx| extract(cx, compose))
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    let entities = extraction["entities"].as_array().unwrap();
    entities
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn a_teams_convention_composes_on_the_built_in() {
    let built_in = collect(defaults).unwrap();
    let extended = collect(compose).unwrap();
    for (id, environment) in [("job:staging", "staging"), ("job:production", "production")] {
        let before = entity(&built_in, id);
        assert_eq!(before["label"], id.trim_start_matches("job:"));
        assert!(before["data"].get("environment").is_none(), "{before}");
        let after = entity(&extended, id);
        assert_eq!(after["label"], format!("Deploy to {environment}"));
        assert_eq!(after["data"]["environment"], environment);
        // Everything else the built-in reads of the job is kept.
        assert_eq!(after["data"]["uses"], before["data"]["uses"]);
    }
    // The rest of the graph is the built-in's, as it draws it.
    assert_eq!(entity(&extended, "job:build"), entity(&built_in, "job:build"));
    assert_eq!(entity(&extended, "trigger:on"), entity(&built_in, "trigger:on"));
    assert_eq!(extended["relationships"], built_in["relationships"]);
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let error = collect(|options| defaults(options).before("steps", [deploys()])).unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `steps`, which it doesn't have; its stages are github-actions-jobs/workflow, github-actions-jobs/jobs, github-actions-jobs/graph"),
        "{error:#}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = collect(|options| {
        defaults(options)
            .before(
                "github-actions-jobs/workflow",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("steps", [deploys()])
    })
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage before `steps`, which it doesn't have"),
        "{error:#}"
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
    let error = format!("{:#}", collect(composition).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
