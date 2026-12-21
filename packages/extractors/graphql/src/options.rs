//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::strings;
use serde_json::Value;

/// The built-in's inputs: the globs selecting the files to read (`inputs.paths`) and those to skip (`inputs.exclude`).
/// They select the files [`crate::collect`] reads; none of the stages takes a part of them. The default reads every
/// file [`crate::DEFAULT_PATHS`] selects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.paths`, at least one glob; `None` reads [`crate::DEFAULT_PATHS`].
    pub paths: Option<Vec<String>>,
    pub exclude: Vec<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let paths = given("paths").map(|paths| strings(paths, "inputs.paths")).transpose()?;
    ensure!(
        paths.as_ref().is_none_or(|paths| !paths.is_empty()),
        "inputs.paths must name at least one glob"
    );
    let exclude = given("exclude")
        .map(|exclude| strings(exclude, "inputs.exclude"))
        .transpose()?
        .unwrap_or_default();
    Ok(Options { paths, exclude })
}
