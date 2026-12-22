//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::layout;
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Diagnostic, fail, repository_path, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs. The default reads the project at the repository's root, the packages its manifest
/// publishes, with the first Python 3 launcher that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: the project's directory, relative to the repository; `"."` for its root. [`crate::packages`]
    /// takes it.
    pub root: String,
    /// `inputs.packages`: the import names to read; none to find them from the manifest. [`crate::packages`] takes it.
    pub packages: Vec<String>,
    /// `inputs.python`: the interpreter that parses the sources; `None` tries each default launcher. [`crate::parse`]
    /// takes it.
    pub python: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            packages: Vec::new(),
            python: None,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let root = match inputs.get("root") {
        Some(value) => text(value, "inputs.root").map_err(|error| invalid_root(&error))?.to_owned(),
        None => ".".to_owned(),
    };
    project_root(&root)?;
    let packages = match inputs.get("packages") {
        Some(value) => strings(value, "inputs.packages").map_err(|error| invalid_packages(&error))?,
        None => Vec::new(),
    };
    check_packages(&packages)?;
    let python = inputs
        .get("python")
        .map(|value| text(value, "inputs.python").map(str::to_owned))
        .transpose()
        .map_err(|error| invalid_python(&error))?;
    if let Some(python) = &python {
        check_python(python)?;
    }
    Ok(Options { root, packages, python })
}

/// That `names` are Python import names, as `inputs.packages`' must be: each a nonempty string without NULs, then
/// each a dotted name such as `acme.client`. The packages stage checks them too.
pub(crate) fn check_packages(names: &[String]) -> Result<()> {
    for name in names {
        text(&json!(name), "inputs.packages").map_err(|error| invalid_packages(&error))?;
    }
    for name in names {
        if name.is_empty() || !name.split('.').all(layout::is_identifier) {
            let problem = anyhow::anyhow!("inputs.packages names Python import names such as `acme` or `acme.client`, not {name:?}");
            return Err(invalid_packages(&problem));
        }
    }
    Ok(())
}

/// The failure of an `inputs.packages` that doesn't name import packages, for `error`.
fn invalid_packages(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.packages isn't a list of Python import names: set it to the packages to read, such as acme or acme.client",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// That `python` names an interpreter as `inputs.python` must: a nonempty string without NULs. The parse stage checks
/// it too.
pub(crate) fn check_python(python: &str) -> Result<()> {
    text(&json!(python), "inputs.python")
        .map(|_| ())
        .map_err(|error| invalid_python(&error))
}

/// The failure of an `inputs.python` that doesn't name an interpreter, for `error`.
fn invalid_python(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.python isn't an interpreter's name: set it to one on PATH, such as python3.12, or to an absolute path",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The project's directory `root` as a repository path, as `inputs.root` gives it and the packages stage reads it.
pub(crate) fn project_root(root: &str) -> Result<String> {
    let value = json!(root);
    text(&value, "inputs.root")
        .and_then(|root| repository_path(root).context("inputs.root must be a directory relative to the project"))
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the project's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
