//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: which manifests to read and the namespace of objects that name none. The default reads every
/// `.yaml` and `.yml` file ([`crate::DEFAULT_PATHS`]) without a namespace for objects that name none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.paths`: the globs selecting the manifests to read, at least one; `None` reads [`crate::DEFAULT_PATHS`].
    pub paths: Option<Vec<String>>,
    /// `inputs.exclude`: the globs of files to skip.
    pub exclude: Vec<String>,
    /// `inputs.renderedManifestsPath`: the one committed file of rendered manifests to read instead of `paths`.
    pub rendered_manifests_path: Option<String>,
    /// `inputs.namespace`: the namespace of the objects that name none.
    pub namespace: Option<String>,
}

/// The input the namespace of objects that name none is.
const NAMESPACE: &str = "inputs.namespace";

/// That `namespace` is what `inputs.namespace` must be: a nonempty string without NULs. [`crate::extract`] checks it so
/// too.
pub(crate) fn check_namespace(namespace: &str) -> Result<()> {
    text(&json!(namespace), NAMESPACE).map(|_| ())
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let namespace = given("namespace").map(|value| text(value, NAMESPACE)).transpose()?;
    if let Some(path) = given("renderedManifestsPath") {
        ensure!(
            given("paths").is_none() && given("exclude").is_none(),
            "inputs.renderedManifestsPath names the one file to read, so inputs.paths and inputs.exclude don't apply"
        );
        return Ok(Options {
            rendered_manifests_path: Some(text(path, "inputs.renderedManifestsPath")?.to_owned()),
            namespace: namespace.map(str::to_owned),
            ..Options::default()
        });
    }
    let paths = given("paths").map(|paths| strings(paths, "inputs.paths")).transpose()?;
    ensure!(
        paths.as_ref().is_none_or(|patterns| !patterns.is_empty()),
        "inputs.paths must name at least one glob"
    );
    let exclude = given("exclude").map(|exclude| strings(exclude, "inputs.exclude")).transpose()?;
    Ok(Options {
        paths,
        exclude: exclude.unwrap_or_default(),
        rendered_manifests_path: None,
        namespace: namespace.map(str::to_owned),
    })
}
