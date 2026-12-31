//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, text};
use serde_json::{Value, json};

/// The built-in's inputs. The default reads the project at the repository's root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: the project's directory relative to the repository, `"."` for its root, the part
    /// [`crate::projects`] takes.
    pub root: String,
}

impl Default for Options {
    fn default() -> Self {
        Options { root: ".".to_owned() }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    project_root(&root)?;
    Ok(Options { root })
}

/// The project's directory `root` as a repository path (`""` for its root), checked as `inputs.root` is: the
/// projects stage reads it so.
pub(crate) fn project_root(root: &str) -> Result<String> {
    let value = json!(root);
    text(&value, "inputs.root")
        .and_then(repository_path)
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the project's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}
