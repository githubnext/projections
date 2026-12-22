//! Running the user's Terraform to export a plan as JSON.

use crate::Run;
use crate::failure::{failing, not_started};
use crate::options::invalid;
use anyhow::Result;
use projections_extractor_sdk::{Context, Diagnostic, Scratch, fail, path};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Runs the user's Terraform, `terraform`: `show -json` of a saved plan, or `plan` then `show -json` of the working
/// directory ([`Run`]), each checked as its inputs are before anything runs; `None` when the revision lacks the plan or
/// directory.
pub fn native(root: &Path, terraform: &str, run: &Run, cx: &Context) -> Result<Option<Value>> {
    crate::options::check_terraform(terraform, run)?;
    let (directory, extra) = match run {
        Run::Saved(relative) => {
            if !cx.subject_exists(relative)? {
                return Ok(None);
            }
            trusted(cx)?;
            let plan = path(root, relative, false, false).map_err(|error| invalid("inputs.planPath", &error))?;
            return show(root, cx, terraform, &plan).map(Some);
        }
        Run::Planned { directory, arguments } => (directory, arguments.clone()),
    };
    trusted(cx)?;
    let relative = directory.as_str();
    if !cx.subject_exists(relative)? {
        return Ok(None);
    }
    let directory = path(root, relative, false, false).map_err(|error| invalid("inputs.directory", &error))?;
    if !directory.is_dir() {
        return Err(fail(
            "inputs.directory isn't a directory at this revision: set it to the Terraform working directory to plan",
            Some(Diagnostic::new("inputs.directory must be a Terraform working directory").at(relative, None)),
        ));
    }
    let scratch = Scratch::temporary("terraform")?;
    let plan = scratch.0.join("projections.tfplan");
    // Materialized revisions omit ignored files: use the working checkout's initialized
    // providers and modules, as installed packages are, unless the definition grants its own.
    let mut environment = BTreeMap::<String, String>::new();
    let relative = directory.strip_prefix(root).unwrap_or(Path::new(""));
    let installed = cx.checkout()?.join(relative).join(".terraform");
    let granted = cx.definition()["execution"]["environment"]
        .as_array()
        .is_some_and(|names| names.iter().any(|n| n == "TF_DATA_DIR"));
    if !granted && installed.is_dir() {
        environment.insert("TF_DATA_DIR".into(), installed.to_string_lossy().into_owned());
    }
    let mut argv = vec![
        format!("-chdir={}", directory.to_string_lossy()),
        "plan".into(),
        "-input=false".into(),
        "-lock=false".into(),
        "-no-color".into(),
        format!("-out={}", plan.to_string_lossy()),
    ];
    argv.extend(extra);
    cx.tool(terraform)
        .args(argv)
        .dir(root)
        .envs(environment)
        .purpose("Planning the Terraform configuration")
        .run()
        .map_err(|error| {
            let summary = if not_started(&error) {
                MISSING
            } else {
                "Terraform couldn't plan the configuration: fix what the first error says, or inputs.planArguments"
            };
            failing(summary, None, error)
        })?;
    show(root, cx, terraform, &plan).map(Some)
}

/// What a Terraform that couldn't start fails with.
const MISSING: &str = "Terraform couldn't start: install it, or set inputs.terraformPath to its executable";

/// Fails unless the invocation trusts the repository, as running Terraform needs.
fn trusted(cx: &Context) -> Result<()> {
    cx.require_trust().map_err(|error| {
        failing(
            "Running Terraform needs trust: review the projection, then pass --trust",
            None,
            error,
        )
    })
}

fn show(root: &Path, cx: &Context, terraform: &str, plan: &Path) -> Result<Value> {
    cx.tool(terraform)
        .args(["show", "-json"])
        .arg(plan.to_string_lossy())
        .dir(root)
        .purpose("Reading the Terraform plan")
        .run_json()
        .map_err(|error| {
            let summary = if not_started(&error) {
                MISSING
            } else {
                "Terraform couldn't show the plan as JSON: check that inputs.terraformPath names the Terraform that made it"
            };
            failing(summary, None, error)
        })
}
