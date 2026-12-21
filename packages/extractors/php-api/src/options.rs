//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::is_identifier;
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{repository_path, strings, text};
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
        Some(value) => text(value, "inputs.root")?.to_owned(),
        None => ".".to_owned(),
    };
    package_root(&root)?;
    let namespaces = match inputs.get("namespaces") {
        Some(value) => strings(value, "inputs.namespaces")?,
        None => Vec::new(),
    };
    check_namespaces(&namespaces)?;
    Ok(Options { root, namespaces })
}

/// That `namespaces` are PHP namespaces, as `inputs.namespaces`' must be: each a nonempty string without NULs, then
/// each a namespace such as `Acme\Ledger`. The declarations stage checks them too.
pub(crate) fn check_namespaces(namespaces: &[String]) -> Result<()> {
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
}

/// The package's directory `root` as a repository path, as `inputs.root` gives it and the manifest stage reads it.
pub(crate) fn package_root(root: &str) -> Result<String> {
    let value = json!(root);
    repository_path(text(&value, "inputs.root")?).context("inputs.root must be a directory relative to the project")
}
