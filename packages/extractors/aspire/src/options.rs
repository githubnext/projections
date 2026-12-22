//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::failure::failing;
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{globs, strings};
use serde_json::Value;

/// The built-in's inputs, the part [`crate::hosts`] takes. The default reads every C# file outside test projects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.include`: the globs of the C# files to read; none reads every one.
    pub include: Vec<String>,
    /// `inputs.exclude`: the globs of the C# files to leave out, beside build output.
    pub exclude: Vec<String>,
    /// `inputs.includeTests`: whether AppHosts in test projects are read too.
    pub include_tests: bool,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: each list is
/// checked as its globs are compiled, in the order the hosts stage compiles them.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let patterns = |name: &str| -> Result<Vec<String>> {
        let label = format!("inputs.{name}");
        let value = inputs.get(name).filter(|value| !value.is_null());
        globs(value, &label)
            .and_then(|_| value.map_or(Ok(vec![]), |value| strings(value, &label)))
            .map_err(|error| invalid_globs(name, error))
    };
    let (include, exclude) = (patterns("include")?, patterns("exclude")?);
    let include_tests = match inputs.get("includeTests") {
        None | Some(Value::Null) => false,
        Some(value) => value
            .as_bool()
            .context("inputs.includeTests must be a boolean")
            .map_err(|error| failing("inputs.includeTests isn't a boolean: set it to true or false", None, error))?,
    };
    Ok(Options {
        include,
        exclude,
        include_tests,
    })
}

/// The failure of `inputs.<name>` (`include` or `exclude`) that isn't a list of globs, for `error`.
pub(crate) fn invalid_globs(name: &str, error: anyhow::Error) -> anyhow::Error {
    let summary = match name {
        "include" => "inputs.include isn't a list of globs: set it to globs of the C# files to read",
        _ => "inputs.exclude isn't a list of globs: set it to globs of the C# files to leave out",
    };
    failing(summary, None, error)
}
