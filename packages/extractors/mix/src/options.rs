//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{input, repository_path};
use serde_json::Value;

/// The built-in's inputs. The default reads the project at the repository's root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root`: the project's directory relative to the repository, `""` for its root, the part
    /// [`crate::projects`] takes.
    pub root: String,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    Ok(Options {
        root: repository_path(input(definition, "root", Some("."))?)?,
    })
}
