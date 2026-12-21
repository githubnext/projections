//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{input, strings, text};
use serde_json::{Value, json};

/// Where the plan document comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// `inputs.planJsonPath` as written: a plan or state document the revision holds.
    Json(String),
    /// What the Terraform executable `terraform` (`inputs.terraformPath`, default `terraform`) shows, with trust.
    Terraform { terraform: String, run: Run },
}

/// What Terraform shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    /// `inputs.planPath` as written: a saved plan the revision holds.
    Saved(String),
    /// A plan of the working directory `inputs.directory` (default `.`), with `inputs.planArguments` too.
    Planned { directory: String, arguments: Vec<String> },
}

/// The built-in's inputs, the part [`crate::plan_stage`] takes. The default plans the repository's root with `terraform`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub plan: Plan,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            plan: Plan::Terraform {
                terraform: "terraform".to_owned(),
                run: Run::Planned {
                    directory: ".".to_owned(),
                    arguments: vec![],
                },
            },
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: with
/// `inputs.planJsonPath` nothing else is read; else `inputs.terraformPath`, then `inputs.planPath`, or
/// `inputs.directory` and `inputs.planArguments`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let plan = if inputs.get("planJsonPath").is_some() {
        Plan::Json(input(definition, "planJsonPath", None)?.to_owned())
    } else {
        let terraform = input(definition, "terraformPath", Some("terraform"))?.to_owned();
        let run = if inputs.get("planPath").is_some() {
            Run::Saved(input(definition, "planPath", None)?.to_owned())
        } else {
            Run::Planned {
                directory: input(definition, "directory", Some("."))?.to_owned(),
                arguments: inputs
                    .get("planArguments")
                    .map(|value| strings(value, "inputs.planArguments"))
                    .transpose()?
                    .unwrap_or_default(),
            }
        };
        Plan::Terraform { terraform, run }
    };
    check(&plan)?;
    Ok(Options { plan })
}

/// That `plan` is what its inputs must be: each path, program and argument a nonempty string without NULs, and no
/// argument choosing the plan file, the directory or a destroy plan. The plan stage checks it so too.
pub(crate) fn check(plan: &Plan) -> Result<()> {
    match plan {
        Plan::Json(path) => nonempty(path, "inputs.planJsonPath"),
        Plan::Terraform { terraform, run } => check_terraform(terraform, run),
    }
}

/// That Terraform's executable `terraform` and what it runs, `run`, are what their inputs must be: each path, program
/// and argument a nonempty string without NULs, and no argument choosing the plan file, the directory or a destroy
/// plan. [`crate::native`] checks them so too, before running anything.
pub(crate) fn check_terraform(terraform: &str, run: &Run) -> Result<()> {
    nonempty(terraform, "inputs.terraformPath")?;
    match run {
        Run::Saved(plan) => nonempty(plan, "inputs.planPath"),
        Run::Planned { directory, arguments } => {
            nonempty(directory, "inputs.directory")?;
            for argument in arguments {
                nonempty(argument, "inputs.planArguments")?;
            }
            ensure!(
                !arguments
                    .iter()
                    .any(|a| a.starts_with("-out") || a.starts_with("-chdir") || a == "-destroy"),
                "inputs.planArguments may not choose the plan file, the directory or a destroy plan"
            );
            Ok(())
        }
    }
}

/// That `value` is what the input `label` must be: a nonempty string without NULs.
fn nonempty(value: &str, label: &str) -> Result<()> {
    text(&json!(value), label).map(|_| ())
}
