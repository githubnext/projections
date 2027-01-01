//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, text};
use serde_json::{Value, json};

/// The built-in's inputs, the part [`crate::workspace`] takes. The default reads the workspace at the repository's
/// root, with the package manager it declares or its lockfile shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root`: the workspace's directory, relative to the repository, as written (`.` for its root).
    pub root: String,
    /// `inputs.packageManager`: the package manager to read it as; `None` for the one it declares or its lockfile
    /// shows.
    pub package_manager: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            package_manager: None,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    workspace_root(&root)?;
    let package_manager = definition["inputs"].get("packageManager").filter(|value| !value.is_null());
    let package_manager = package_manager
        .map(|value| text(value, "inputs.packageManager"))
        .transpose()
        .map_err(|error| invalid_package_manager(&error))?;
    package_manager.map(self::package_manager).transpose()?;
    Ok(Options {
        root,
        package_manager: package_manager.map(str::to_owned),
    })
}

/// The package manager `name` names, checked as `inputs.packageManager` is: one of those the extractor reads
/// ([`crate::manager::SUPPORTED`]). The workspace stage checks it before anything else, so it fails on every revision
/// as the input does.
pub(crate) fn package_manager(name: &str) -> Result<&str> {
    text(&json!(name), "inputs.packageManager").map_err(|error| invalid_package_manager(&error))?;
    if !crate::manager::SUPPORTED.contains(&name) {
        return Err(crate::manager::unsupported(name));
    }
    Ok(name)
}

/// The failure of an `inputs.packageManager` that isn't a package manager's name, for `error`.
fn invalid_package_manager(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.packageManager isn't a package manager: set it to npm, pnpm, yarn or bun",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The workspace directory `root` names, as a repository path (`""` for the repository's root), checked and
/// normalized as `inputs.root` is.
pub(crate) fn workspace_root(root: &str) -> Result<String> {
    let value = json!(root);
    text(&value, "inputs.root")
        // A declared path separates its folders with `/` alone, on every system.
        .and_then(|root| projections_extractor_sdk::declared(root).and_then(|()| repository_path(root)))
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the workspace's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The inputs as `projections doctor` reads them before extracting, leniently: `inputs.root` as written when it's a
/// string (else `.`), and `inputs.packageManager`, failing when it isn't a string.
pub(crate) fn before_extracting(definition: &Value) -> (&str, Result<Option<&str>>) {
    let inputs = &definition["inputs"];
    let root = inputs["root"].as_str().unwrap_or(".");
    let package_manager = inputs.get("packageManager").filter(|value| !value.is_null());
    (root, package_manager.map(|value| text(value, "inputs.packageManager")).transpose())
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
