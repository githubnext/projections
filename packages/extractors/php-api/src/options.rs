//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::is_identifier;
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{Diagnostic, fail, repository_path, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: [`crate::manifest`] takes the root, [`crate::declarations`] the namespaces. The default reads
/// the package at the repository's root, every namespace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: the package's directory, relative to the repository; `"."` for its root.
    pub root: String,
    /// `inputs.namespaces`: the namespaces the API is scoped to; none for every namespace.
    pub namespaces: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            namespaces: Vec::new(),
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
    package_root(&root)?;
    let namespaces = match inputs.get("namespaces") {
        Some(value) => strings(value, "inputs.namespaces").map_err(|error| invalid_namespaces(&error))?,
        None => Vec::new(),
    };
    check_namespaces(&namespaces)?;
    Ok(Options { root, namespaces })
}

/// That `namespaces` are PHP namespaces, as `inputs.namespaces`' must be: each a nonempty string without NULs, then
/// each a namespace such as `Acme\Ledger`. The declarations stage checks them too.
pub(crate) fn check_namespaces(namespaces: &[String]) -> Result<()> {
    (|| {
        for namespace in namespaces {
            text(&json!(namespace), "inputs.namespaces")?;
        }
        for namespace in namespaces {
            ensure!(
                !namespace.trim_matches('\\').is_empty() && namespace.trim_matches('\\').split('\\').all(is_identifier),
                "inputs.namespaces names PHP namespaces such as `Acme\\Ledger`, not {namespace:?}"
            );
        }
        Ok(())
    })()
    .map_err(|error| invalid_namespaces(&error))
}

/// The package's directory `root` as a repository path, as `inputs.root` gives it and the manifest stage reads it.
pub(crate) fn package_root(root: &str) -> Result<String> {
    let value = json!(root);
    text(&value, "inputs.root")
        .and_then(|root| repository_path(root).context("inputs.root must be a directory relative to the project"))
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the package's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.namespaces` that doesn't name PHP namespaces, for `error`.
fn invalid_namespaces(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.namespaces doesn't name PHP namespaces: set it to the namespaces to show, such as Acme\\Ledger",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
