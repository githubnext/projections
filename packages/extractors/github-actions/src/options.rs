//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::constants::WORKFLOW_PATH;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, text};
use serde_json::{Value, json};

/// The built-in's inputs. The default names no workflow, so it's for a composition that reads none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.workflowPath`: the workflow file, relative to the repository, the part [`crate::workflow`] takes.
    pub workflow_path: String,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    Ok(Options {
        workflow_path: input(definition, WORKFLOW_PATH, None)
            .map_err(|error| invalid_workflow_path(&error))?
            .to_owned(),
    })
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => json!({}),
        inputs => inputs.clone(),
    }
}

/// The workflow file `path` names, checked as `inputs.workflowPath` is: a nonempty string without NULs. The workflow
/// stage reads it so.
pub(crate) fn workflow_path(path: &str) -> Result<&str> {
    text(&json!(path), &format!("inputs.{WORKFLOW_PATH}")).map_err(|error| invalid_workflow_path(&error))?;
    Ok(path)
}

/// The failure of an `inputs.workflowPath` that doesn't name a file, for `error`.
fn invalid_workflow_path(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.workflowPath doesn't name a workflow: set it to the workflow file's path, such as .github/workflows/ci.yml",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
