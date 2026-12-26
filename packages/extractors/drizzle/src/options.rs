//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail};
use serde_json::Value;

/// The built-in's inputs, the part [`crate::files`] takes. The default finds the migrations folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.out`: the migrations folder, relative to the project.
    pub out: Option<String>,
    /// `inputs.config`: the drizzle-kit config file whose `out` names the migrations folder; read only without
    /// `inputs.out`, which wins.
    pub config: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if let Some(out) = inputs.get("out") {
        let Some(out) = out.as_str() else {
            return Err(fail(
                "inputs.out isn't a folder: set it to the migrations folder, relative to the project",
                Some(Diagnostic::new("inputs.out must name the migrations folder")),
            ));
        };
        crate::locate::named(out)?;
        return Ok(Options {
            out: Some(out.to_owned()),
            config: None,
        });
    }
    let config = match inputs.get("config") {
        Some(config) => match config.as_str() {
            Some(config) => Some(config.to_owned()),
            None => {
                return Err(fail(
                    "inputs.config isn't a file: set it to the drizzle-kit config file, relative to the project",
                    Some(Diagnostic::new("inputs.config must name a drizzle-kit config file")),
                ));
            }
        },
        None => None,
    };
    Ok(Options { out: None, config })
}
