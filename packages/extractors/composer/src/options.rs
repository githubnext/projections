//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, globs, input, repository_path, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs, the part [`crate::projects`] takes. The default reads every project in the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root`: the directory whose projects are read, relative to the repository, as written (`.` for its
    /// root).
    pub root: String,
    /// `inputs.exclude`: the globs of the manifests to leave out, relative to the root.
    pub exclude: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            exclude: vec![],
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    projects_root(&root)?;
    let exclude = definition["inputs"].get("exclude");
    globs(exclude, "inputs.exclude").map_err(|error| invalid_exclude(&error))?;
    Ok(Options {
        root,
        exclude: exclude
            .map_or(Ok(vec![]), |exclude| strings(exclude, "inputs.exclude"))
            .map_err(|error| invalid_exclude(&error))?,
    })
}

/// The directory `root` names, as a repository path (`""` for the repository's root), checked and normalized as
/// `inputs.root` is.
pub(crate) fn projects_root(root: &str) -> Result<String> {
    let value = json!(root);
    text(&value, "inputs.root")
        .and_then(repository_path)
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the projects' directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.exclude` that isn't a list of globs, for `error`.
pub(crate) fn invalid_exclude(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.exclude isn't a list of globs: set it to globs of the composer.json files to leave out, relative to inputs.root",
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
