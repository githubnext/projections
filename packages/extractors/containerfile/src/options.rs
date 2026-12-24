//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings};
use serde_json::Value;

/// The built-in's inputs. The default reads every file [`crate::DEFAULT_PATHS`] matches and approves every registry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.paths`: the globs selecting the Containerfiles to read, at least one; `None` reads
    /// [`crate::DEFAULT_PATHS`].
    pub paths: Option<Vec<String>>,
    /// `inputs.exclude`: the globs of files to skip.
    pub exclude: Vec<String>,
    /// `inputs.approvedRegistries`: the registries base images may come from (`registry.example.com`, `docker.io` for
    /// images that name none). Empty approves every one, and marks none.
    pub approved_registries: Vec<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let list = |name: &str, summary: &str| -> Result<Option<Vec<String>>> {
        given(name)
            .map(|value| strings(value, &format!("inputs.{name}")))
            .transpose()
            .map_err(|error| invalid(summary, &error))
    };
    let paths = list(
        "paths",
        "inputs.paths isn't a list of globs: set it to the globs of the Containerfiles to read, such as docker/**/Dockerfile",
    )?;
    if paths.as_ref().is_some_and(Vec::is_empty) {
        return Err(invalid(
            "inputs.paths isn't a list of globs: set it to the globs of the Containerfiles to read, such as docker/**/Dockerfile",
            &anyhow::anyhow!("inputs.paths must name at least one glob"),
        ));
    }
    let exclude = list(
        "exclude",
        "inputs.exclude isn't a list of globs: set it to the globs of the files to leave out",
    )?;
    let approved_registries = list(
        "approvedRegistries",
        "inputs.approvedRegistries isn't a list of registries: set it to registry hosts, such as registry.example.com",
    )?;
    Ok(Options {
        paths,
        exclude: exclude.unwrap_or_default(),
        approved_registries: approved_registries.unwrap_or_default(),
    })
}

/// The failure of an input that isn't what it must be, for `summary` and `error`.
pub(crate) fn invalid(summary: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}
