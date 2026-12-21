//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's secret-naming convention composed on
//! top of the built-in's default composition, through the public library alone, without changing the built-in. Its stage
//! is the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_terraform_configuration::{
    Options, Pipeline, SENSITIVE, STAGE_CONFIGURATION, Stage, defaults, extract, sensitive_name,
};
use serde_json::{Map, Value, json};
use std::fs;
use std::rc::Rc;

const MAIN: &str = r#"resource "aws_ssm_parameter" "reporting" {
  name  = "/app/reporting"
  type  = "SecureString"
  value = "reports/fixture-dsn-never-persist@db.internal:5432/reports"
}

resource "aws_lambda_function" "export" {
  function_name = "export"
  environment {
    variables = {
      MODE = "nightly"
    }
  }
  warehouse_dsn = "export/fixture-dsn-never-persist@acme:443/warehouse"
  password      = "fixture-password-never-persist"
}

locals {
  billing_dsn = "billing/fixture-dsn-never-persist@db.internal:5432/billing"
  region      = "us-east-1"
}

variable "audit_dsn" {
  type    = string
  default = "audit/fixture-dsn-never-persist@db.internal:5432/audit"
}
"#;

/// The team's convention: a `*_dsn` name holds a database DSN, whose password is in it, so its value is a secret. Its
/// DSNs are written `user/password@host:port/database`, which isn't a URL, so the built-in's URL rule doesn't see them.
fn dsn() -> Stage {
    Stage::new("dsn", |database| {
        database.secret = Rc::new(|name| sensitive_name(name) || name.ends_with("_dsn"));
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_CONFIGURATION, [dsn()])
}

/// The extraction `pipeline` make of a module whose configuration is `MAIN`.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.tf"), MAIN).unwrap();
    let definition = json!({"id": "modules", "extractor": "terraform-modules", "inputs": {}});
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
fn a_teams_secret_names_compose_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    // The built-in can't know a DSN holds a password: it copies all four. The convention replaces the three under
    // `*_dsn` names, and leaves the parameter's `value`, which its name doesn't cover.
    assert_eq!(built_in.to_string().matches("fixture-dsn-never-persist").count(), 4, "{built_in}");
    assert_eq!(extended.to_string().matches("fixture-dsn-never-persist").count(), 1, "{extended}");
    assert!(
        entities(&extended)["aws_ssm_parameter.reporting"]
            .to_string()
            .contains("fixture-dsn-never-persist"),
        "{extended}"
    );

    // Everything else is as the built-in draws it: only the values under `*_dsn` names are replaced.
    let (built_in, extended) = (entities(&built_in), entities(&extended));
    assert_eq!(extended.keys().collect::<Vec<_>>(), built_in.keys().collect::<Vec<_>>());
    for (id, entity) in &built_in {
        let mut expected = entity.clone();
        if let Some(values) = expected["data"].get_mut("values").and_then(Value::as_object_mut) {
            for (key, value) in values.iter_mut() {
                if key.ends_with("_dsn") || (id == "local.billing_dsn" && key == "value") {
                    *value = json!(SENSITIVE);
                }
            }
        }
        if id == "var.audit_dsn" {
            expected["data"]["values"]["default"] = json!(SENSITIVE);
        }
        assert_eq!(&extended[id], &expected, "{id}");
    }
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "modules", "extractor": "terraform-modules", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("plan", [dsn()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `plan`")
            && error.contains("terraform-modules/files, terraform-modules/configuration, terraform-modules/graph"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "modules", "extractor": "terraform-modules", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "terraform-modules/files",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("plan", [dsn()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `plan`, which it doesn't have"), "{error}");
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
    let definition = json!({"id": "modules", "extractor": "terraform-modules", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
