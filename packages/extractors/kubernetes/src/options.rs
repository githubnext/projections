//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::Value;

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

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let namespace = given("namespace")
        .map(|value| text(value, "inputs.namespace"))
        .transpose()
        .map_err(|error| {
            invalid(
                "inputs.namespace isn't a namespace: set it to the namespace of the objects that name none",
                &error,
            )
        })?;
    if let Some(path) = given("renderedManifestsPath") {
        if given("paths").is_some() || given("exclude").is_some() {
            return Err(fail(
                "inputs.renderedManifestsPath names the one file to read, so inputs.paths and inputs.exclude don't apply: remove them",
                None,
            ));
        }
        let path = text(path, "inputs.renderedManifestsPath").map_err(|error| {
            invalid(
                "inputs.renderedManifestsPath isn't a file's path: set it to the rendered manifests' path, relative to the repository's root",
                &error,
            )
        })?;
        return Ok(Options {
            rendered_manifests_path: Some(path.to_owned()),
            namespace: namespace.map(str::to_owned),
            ..Options::default()
        });
    }
    let paths = given("paths")
        .map(|paths| strings(paths, "inputs.paths"))
        .transpose()
        .map_err(|error| invalid_paths(&error))?;
    if paths.as_ref().is_some_and(Vec::is_empty) {
        return Err(invalid_paths(&anyhow::anyhow!("inputs.paths must name at least one glob")));
    }
    let exclude = given("exclude")
        .map(|exclude| strings(exclude, "inputs.exclude"))
        .transpose()
        .map_err(|error| invalid_exclude(&error))?;
    Ok(Options {
        paths,
        exclude: exclude.unwrap_or_default(),
        rendered_manifests_path: None,
        namespace: namespace.map(str::to_owned),
    })
}

/// The failure of an input that isn't what it must be, for `summary` and `error`.
fn invalid(summary: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

/// The failure of an `inputs.paths` that doesn't select manifests, for `error`.
pub(crate) fn invalid_paths(error: &anyhow::Error) -> anyhow::Error {
    invalid(
        "inputs.paths isn't a list of globs: set it to the globs of the manifests to read, such as deploy/**/*.yaml",
        error,
    )
}

/// The failure of an `inputs.exclude` that isn't a list of globs, for `error`.
pub(crate) fn invalid_exclude(error: &anyhow::Error) -> anyhow::Error {
    invalid(
        "inputs.exclude isn't a list of globs: set it to the globs of the files to leave out",
        error,
    )
}
