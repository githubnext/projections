//! Running the user's Terraform to export a plan as JSON.

use crate::Run;
use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, Scratch, path};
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
            let plan = path(root, relative, false, false)?;
            return show(root, cx, terraform, &plan).map(Some);
        }
        Run::Planned { directory, arguments } => (directory, arguments.clone()),
    };
    cx.require_trust()?;
    let relative = directory.as_str();
    if !cx.subject_exists(relative)? {
        return Ok(None);
    }
    let directory = path(root, relative, false, false)?;
    ensure!(directory.is_dir(), "inputs.directory must be a Terraform working directory");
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
        .run()?;
    show(root, cx, terraform, &plan).map(Some)
}

fn show(root: &Path, cx: &Context, terraform: &str, plan: &Path) -> Result<Value> {
    cx.tool(terraform)
        .args(["show", "-json"])
        .arg(plan.to_string_lossy())
        .dir(root)
        .purpose("Reading the Terraform plan")
        .run_json()
}
