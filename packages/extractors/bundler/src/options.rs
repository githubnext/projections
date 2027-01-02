//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, repository_path, text};
use serde_json::{Value, json};

/// The built-in's inputs, the part [`crate::files`] takes. The default reads `Gemfile.lock` (or `gems.locked`) at the
/// repository's root, else the gemspec beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.gemspec` as written: the gem whose lockfile is the one beside it, and whose declarations stand in for
    /// the lockfile when the revision doesn't track one.
    pub gemspec: Option<String>,
    /// `inputs.lockfile` as written: the lockfile to read; `None` reads the one beside the gemspec, or at the root.
    pub lockfile: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let named = |name: &str| -> Result<Option<String>> {
        let Some(value) = inputs.get(name) else { return Ok(None) };
        let label = format!("inputs.{name}");
        let path = text(value, &label).map_err(|error| invalid(&label, &error))?;
        file(path, &label)?;
        Ok(Some(path.to_owned()))
    };
    let gemspec = named("gemspec")?;
    Ok(Options {
        gemspec,
        lockfile: named("lockfile")?,
    })
}

/// The file `path` names, as a repository path, checked as the input `label` is: a nonempty string without NULs, in
/// the repository. The files stage reads `gemspec` and `lockfile` so.
pub(crate) fn file(path: &str, label: &str) -> Result<String> {
    text(&json!(path), label)
        // A declared path separates its folders with `/` alone, on every system.
        .and_then(|path| projections_extractor_sdk::declared(path).and_then(|()| repository_path(path)))
        .map_err(|error| invalid(label, &error))
}

/// The failure of the input `label` (`inputs.gemspec`, `inputs.lockfile`) when it doesn't name a file in the
/// repository, for `error`.
fn invalid(label: &str, error: &anyhow::Error) -> anyhow::Error {
    let file = if label == "inputs.gemspec" { "gemspec" } else { "lockfile" };
    fail(
        format!("{label} isn't a file in the repository: set it to the {file}'s path, relative to the repository's root"),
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
