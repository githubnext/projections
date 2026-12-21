//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{repository_path, text};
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
        let path = text(value, &label)?;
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
    repository_path(text(&json!(path), label)?)
}
