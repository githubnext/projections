//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{globs, input, repository_path, strings, text};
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
    let root = input(definition, "root", Some("."))?.to_owned();
    projects_root(&root)?;
    let exclude = definition["inputs"].get("exclude");
    globs(exclude, "inputs.exclude")?;
    Ok(Options {
        root,
        exclude: exclude.map_or(Ok(vec![]), |exclude| strings(exclude, "inputs.exclude"))?,
    })
}

/// The directory `root` names, as a repository path (`""` for the repository's root), checked and normalized as
/// `inputs.root` is.
pub(crate) fn projects_root(root: &str) -> Result<String> {
    let value = json!(root);
    repository_path(text(&value, "inputs.root")?)
}
