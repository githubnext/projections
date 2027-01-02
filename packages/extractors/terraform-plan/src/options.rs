//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, strings, text};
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
        Plan::Json(named(definition, "planJsonPath", None)?)
    } else {
        let terraform = named(definition, "terraformPath", Some("terraform"))?;
        let run = if inputs.get("planPath").is_some() {
            Run::Saved(named(definition, "planPath", None)?)
        } else {
            Run::Planned {
                directory: named(definition, "directory", Some("."))?,
                arguments: inputs
                    .get("planArguments")
                    .map(|value| strings(value, "inputs.planArguments"))
                    .transpose()
                    .map_err(|error| invalid("inputs.planArguments", &error))?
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
            if arguments
                .iter()
                .any(|a| a.starts_with("-out") || a.starts_with("-chdir") || a == "-destroy")
            {
                return Err(fail(
                    "inputs.planArguments may not choose the plan file, the directory or a destroy plan: leave -out, -chdir and -destroy out of it",
                    None,
                ));
            }
            Ok(())
        }
    }
}

/// That `value` is what the input `label` must be: a nonempty string without NULs.
fn nonempty(value: &str, label: &str) -> Result<()> {
    text(&json!(value), label).map(|_| ()).map_err(|error| invalid(label, &error))
}

/// The input `inputs.<name>` as written, or `fallback` without it, failing as an invalid one does.
fn named(definition: &Value, name: &str, fallback: Option<&str>) -> Result<String> {
    input(definition, name, fallback)
        .map(str::to_owned)
        .map_err(|error| invalid(&format!("inputs.{name}"), &error))
}

/// The failure of the input `label` that isn't what it must be, for `error`.
pub(crate) fn invalid(label: &str, error: &anyhow::Error) -> anyhow::Error {
    let summary = match label {
        "inputs.planJsonPath" => {
            "inputs.planJsonPath isn't a file's path: set it to the plan or state JSON's path, relative to the repository's root"
        }
        "inputs.terraformPath" => "inputs.terraformPath isn't a program: set it to Terraform's executable, such as terraform",
        "inputs.planPath" => "inputs.planPath isn't a file's path: set it to the saved plan's path, relative to the repository's root",
        "inputs.directory" => {
            "inputs.directory isn't a directory: set it to the Terraform working directory, relative to the repository's root"
        }
        _ => "inputs.planArguments isn't a list of arguments: set it to what terraform plan takes, one string each",
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}
