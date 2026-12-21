//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::{Classes, Groups};
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{globs, strings, text};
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
    let paths = given("paths").map(|paths| strings(paths, "inputs.paths")).transpose()?;
    if let Some(paths) = &paths {
        check_paths(paths)?;
    }
    let exclude = given("exclude");
    globs(exclude, "inputs.exclude")?;
    let exclude = exclude.map_or(Ok(vec![]), |exclude| strings(exclude, "inputs.exclude"))?;
    let groups = Groups::read(inputs.get("groups")).context("inputs.groups")?;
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
        text(&json!(path), "inputs.paths")?;
    }
    ensure!(!paths.is_empty(), "inputs.paths must name at least one glob");
    Ok(())
}
