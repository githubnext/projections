//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{input, repository_path};
use serde_json::Value;

/// The built-in's inputs. The default reads the `go.mod` at the project's root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.module`: the module's directory relative to the project, `""` for its root, the part
    /// [`crate::manifest`] takes.
    pub module: String,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    Ok(Options {
        module: repository_path(input(definition, "module", Some("."))?)?,
    })
}
