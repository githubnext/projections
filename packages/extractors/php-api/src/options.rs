//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::is_identifier;
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{repository_path, strings, text};
use serde_json::Value;

/// The built-in's inputs, the part [`crate::manifest`] takes. The default reads the package at the repository's root,
/// every namespace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root`: the package's directory, relative to the repository; `""` for its root.
    pub root: String,
    /// `inputs.namespaces`: the namespaces the API is scoped to; none for every namespace.
    pub namespaces: Vec<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let root = match inputs.get("root") {
        Some(value) => repository_path(text(value, "inputs.root")?).context("inputs.root must be a directory relative to the project")?,
        None => String::new(),
    };
    let namespaces = match inputs.get("namespaces") {
        Some(value) => strings(value, "inputs.namespaces")?,
        None => Vec::new(),
    };
    for namespace in &namespaces {
        ensure!(
            !namespace.trim_matches('\\').is_empty() && namespace.trim_matches('\\').split('\\').all(is_identifier),
            "inputs.namespaces names PHP namespaces such as `Acme\\Ledger`, not {namespace:?}"
        );
    }
    Ok(Options { root, namespaces })
}
