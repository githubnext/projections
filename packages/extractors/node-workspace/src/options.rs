//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{input, repository_path, text};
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
    let root = input(definition, "root", Some("."))?.to_owned();
    workspace_root(&root)?;
    let package_manager = definition["inputs"].get("packageManager").filter(|value| !value.is_null());
    let package_manager = package_manager.map(|value| text(value, "inputs.packageManager")).transpose()?;
    package_manager.map(self::package_manager).transpose()?;
    Ok(Options {
        root,
        package_manager: package_manager.map(str::to_owned),
    })
}

/// The package manager `name` names, checked as `inputs.packageManager` is: a nonempty string without NULs. The
/// workspace stage checks it before anything else, so it fails on every revision as the input does.
pub(crate) fn package_manager(name: &str) -> Result<&str> {
    text(&json!(name), "inputs.packageManager")?;
    Ok(name)
}

/// The workspace directory `root` names, as a repository path (`""` for the repository's root), checked and
/// normalized as `inputs.root` is.
pub(crate) fn workspace_root(root: &str) -> Result<String> {
    let value = json!(root);
    repository_path(text(&value, "inputs.root")?)
}

/// The inputs as `projections doctor` reads them before extracting, leniently: `inputs.root` as written when it's a
/// string (else `.`), and `inputs.packageManager`, failing when it isn't a string.
pub(crate) fn before_extracting(definition: &Value) -> (&str, Result<Option<&str>>) {
    let inputs = &definition["inputs"];
    let root = inputs["root"].as_str().unwrap_or(".");
    let package_manager = inputs.get("packageManager").filter(|value| !value.is_null());
    (root, package_manager.map(|value| text(value, "inputs.packageManager")).transpose())
}
