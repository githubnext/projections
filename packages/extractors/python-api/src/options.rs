//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::layout;
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{repository_path, strings, text};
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
        Some(value) => text(value, "inputs.root")?.to_owned(),
        None => ".".to_owned(),
    };
    project_root(&root)?;
    let packages = match inputs.get("packages") {
        Some(value) => strings(value, "inputs.packages")?,
        None => Vec::new(),
    };
    check_packages(&packages)?;
    let python = inputs
        .get("python")
        .map(|value| text(value, "inputs.python").map(str::to_owned))
        .transpose()?;
    if let Some(python) = &python {
        check_python(python)?;
    }
    Ok(Options { root, packages, python })
}

/// That `names` are Python import names, as `inputs.packages`' must be: each a nonempty string without NULs, then
/// each a dotted name such as `acme.client`. The packages stage checks them too.
pub(crate) fn check_packages(names: &[String]) -> Result<()> {
    for name in names {
        text(&json!(name), "inputs.packages")?;
    }
    for name in names {
        ensure!(
            !name.is_empty() && name.split('.').all(layout::is_identifier),
            "inputs.packages names Python import names such as `acme` or `acme.client`, not {name:?}"
        );
    }
    Ok(())
}

/// That `python` names an interpreter as `inputs.python` must: a nonempty string without NULs. The parse stage checks
/// it too.
pub(crate) fn check_python(python: &str) -> Result<()> {
    text(&json!(python), "inputs.python").map(|_| ())
}

/// The project's directory `root` as a repository path, as `inputs.root` gives it and the packages stage reads it.
pub(crate) fn project_root(root: &str) -> Result<String> {
    let value = json!(root);
    repository_path(text(&value, "inputs.root")?).context("inputs.root must be a directory relative to the project")
}
