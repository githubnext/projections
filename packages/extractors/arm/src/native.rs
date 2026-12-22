//! Running the user's Azure CLI for a template's what-if and compiled dependencies.

use crate::Native;
use crate::failure::{failing, not_started};
use crate::options::{check_native, invalid, parameter_file};
use anyhow::Result;
use projections_extractor_sdk::{Context, path, read_json};
use serde_json::Value;
use std::path::Path;

/// Runs the user's Azure CLI for the template `native` names ([`Native`], checked as its inputs are before anything
/// runs), with trust: what-if, and `bicep build` for a Bicep template's dependencies (an ARM template is read as it is).
/// The what-if result and the compiled template; `None` when the revision lacks the template.
pub fn native(root: &Path, native: &Native, cx: &Context) -> Result<Option<(Value, Option<Value>)>> {
    check_native(native)?;
    cx.require_trust().map_err(|error| {
        failing(
            "Running the Azure CLI's what-if needs trust: review the projection, then pass --trust",
            None,
            error,
        )
    })?;
    let relative = native.template_file.as_deref().unwrap_or_default();
    if !cx.subject_exists(relative)? {
        return Ok(None);
    }
    let template = path(root, relative, false, false).map_err(|error| invalid("inputs.templateFile", &error))?;
    let mut argv = vec![
        "deployment".into(),
        native.scope.clone(),
        "what-if".into(),
        "--template-file".into(),
        template.to_string_lossy().into_owned(),
        "--no-pretty-print".into(),
        "--result-format".into(),
        "FullResourcePayloads".into(),
        "--only-show-errors".into(),
    ];
    scope_options(native, &mut argv);
    parameters(root, &native.parameters, &mut argv)?;
    let result = cx
        .tool(&native.az)
        .args(argv)
        .dir(root)
        .purpose("Previewing the deployment's changes")
        .run_json()
        .map_err(|error| {
            let summary = if not_started(&error) {
                MISSING
            } else {
                "The Azure CLI's what-if failed: sign in with az login, or fix what the first error says"
            };
            failing(summary, None, error)
        })?;
    let compiled = if relative.ends_with(".bicep") {
        cx.tool(&native.az)
            .args(["bicep", "build", "--file"])
            .arg(template.to_string_lossy())
            .arg("--stdout")
            .dir(root)
            .purpose("Compiling the Bicep template")
            .run_json()
            .map_err(|error| {
                let summary = if not_started(&error) {
                    MISSING
                } else {
                    "The Azure CLI couldn't compile the Bicep template: fix what the first error says"
                };
                failing(summary, None, error)
            })?
    } else {
        read_json(root, relative).map_err(|error| failing("The ARM template doesn't parse as JSON: fix it", Some(relative), error))?
    };
    Ok(Some((result, Some(compiled))))
}

/// What an Azure CLI that couldn't start fails with.
const MISSING: &str = "The Azure CLI couldn't start: install it, or set inputs.azPath to its executable";

/// The deployment-scope flags (`--resource-group`, `--location`, …) the scope requires or allows, as [`check_native`]
/// checked them; a value the scope doesn't take is left out.
fn scope_options(native: &Native, argv: &mut Vec<String>) {
    let (group, location, subscription) = (
        ("--resource-group", &native.resource_group),
        ("--location", &native.location),
        ("--subscription", &native.subscription),
    );
    let flags = match native.scope.as_str() {
        "group" => vec![group, ("--mode", &native.mode), subscription],
        "sub" => vec![location, subscription],
        "tenant" => vec![location],
        _ => vec![("--management-group-id", &native.management_group_id), location],
    };
    for (flag, value) in flags {
        if let Some(value) = value {
            argv.push(flag.into());
            argv.push(value.clone());
        }
    }
}

/// `--parameters` for each parameter file or `name=value` pair.
fn parameters(root: &Path, parameters: &[String], argv: &mut Vec<String>) -> Result<()> {
    for parameter in parameters {
        argv.push("--parameters".into());
        if parameter_file(parameter) {
            let file = path(root, parameter, false, false).map_err(|error| invalid("inputs.parameters", &error))?;
            argv.push(file.to_string_lossy().into_owned());
        } else {
            argv.push(parameter.clone());
        }
    }
    Ok(())
}
