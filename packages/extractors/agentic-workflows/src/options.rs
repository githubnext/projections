//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::{Classes, Groups};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, globs, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: the files stage takes the paths and exclusions, the workflows and capabilities stages the
/// classes, the groups stage the groups ([`crate::files`], [`crate::workflows`], [`crate::capabilities_stage`],
/// [`crate::groups_stage`]). The default reads [`crate::DEFAULT_PATHS`], with no classes and no groups.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// `inputs.paths` as written: the globs of the workflow files to read, at least one; `None` reads
    /// [`crate::DEFAULT_PATHS`].
    pub paths: Option<Vec<String>>,
    /// `inputs.exclude` as written: the globs of the workflow files left out.
    pub exclude: Vec<String>,
    /// `inputs.classes`, read and checked ([`Classes::read`]).
    pub classes: Classes,
    /// `inputs.groups`, read and checked ([`Groups::read`]).
    pub groups: Groups,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the classes, the
/// paths, the exclusions, then the groups.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let classes = Classes::read(inputs.get("classes"))?;
    let paths = given("paths")
        .map(|paths| strings(paths, "inputs.paths"))
        .transpose()
        .map_err(|error| invalid_paths(&error))?;
    if let Some(paths) = &paths {
        check_paths(paths)?;
    }
    let exclude = given("exclude");
    globs(exclude, "inputs.exclude").map_err(|error| invalid_exclude(&error))?;
    let exclude = exclude
        .map_or(Ok(vec![]), |exclude| strings(exclude, "inputs.exclude"))
        .map_err(|error| invalid_exclude(&error))?;
    let groups = Groups::read(inputs.get("groups"))?;
    Ok(Options {
        paths,
        exclude,
        classes,
        groups,
    })
}

/// That `paths` names at least one glob, each a nonempty string without NULs, as `inputs.paths` must. The files stage
/// and [`crate::workflow_files`] check them so too.
pub(crate) fn check_paths(paths: &[String]) -> Result<()> {
    for path in paths {
        text(&json!(path), "inputs.paths").map_err(|error| invalid_paths(&error))?;
    }
    if paths.is_empty() {
        return Err(invalid_paths(&anyhow::anyhow!("inputs.paths must name at least one glob")));
    }
    Ok(())
}

/// The failure of an `inputs.paths` that doesn't select workflow files, for `error`.
pub(crate) fn invalid_paths(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.paths isn't a list of globs: set it to the globs of the workflow files, such as .github/workflows/*.md",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.exclude` that isn't a list of globs, for `error`.
pub(crate) fn invalid_exclude(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.exclude isn't a list of globs: set it to the globs of the workflow files to leave out",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.classes` that isn't an object of class name to globs, for `error`.
pub(crate) fn invalid_classes(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.classes isn't an object of class name to globs: set each class to a glob or a list of globs",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.groups` that isn't `"prefix"` or an object of group name to globs, for `error`.
pub(crate) fn invalid_groups(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.groups isn't \"prefix\" or an object of group name to globs: set it to one of them",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}

/// The options a Starlark script's `pipeline(options, inputs)` receives (experimental): the built-in's inputs as the
/// definition writes them, which [`options`] read and checked.
#[cfg(feature = "scripts")]
pub(crate) fn script_options(definition: &Value) -> Value {
    let inputs = &definition["inputs"];
    json!({"paths": inputs["paths"], "exclude": inputs["exclude"], "classes": inputs["classes"], "groups": inputs["groups"]})
}
