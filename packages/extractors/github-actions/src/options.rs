//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::constants::WORKFLOW_PATH;
use anyhow::Result;
use projections_extractor_sdk::input;
use serde_json::Value;

/// The built-in's inputs. The default names no workflow, so it's for a composition that reads none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.workflowPath`: the workflow file, relative to the repository, the part [`crate::workflow`] takes.
    pub workflow_path: String,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    Ok(Options {
        workflow_path: input(definition, WORKFLOW_PATH, None)?.to_owned(),
    })
}
