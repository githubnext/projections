//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::conventions::{self, Rule};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};
use std::fmt;
use std::sync::Arc;

/// The built-in's inputs: the files stage takes the paths and exclusions, the conventions stage the naming rule and
/// the entities stage whether to infer foreign keys ([`crate::files`], [`crate::conventions()`], [`crate::entities`]).
/// The default reads every application source, names tables as the ORM does and infers foreign keys.
#[derive(Clone)]
pub struct Options {
    /// `inputs.paths` (a single path as a list of one), as written: the directories and files whose models are read,
    /// at least one; `None` reads every application source.
    pub paths: Option<Vec<String>>,
    /// `inputs.exclude` (a single path as a list of one), as written: the directories and files left out.
    pub exclude: Vec<String>,
    /// `inputs.inferForeignKeys`: whether `<table>_id` columns are linked to the table they name.
    pub infer_foreign_keys: bool,
    /// `inputs.conventions`' table naming rule, read and checked ([`conventions::read`]); `None` keeps the ORM's names.
    pub naming: Option<Arc<Rule>>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            paths: None,
            exclude: vec![],
            infer_foreign_keys: true,
            naming: None,
        }
    }
}

impl fmt::Debug for Options {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Options")
            .field("paths", &self.paths)
            .field("exclude", &self.exclude)
            .field("infer_foreign_keys", &self.infer_foreign_keys)
            .field("naming", &self.naming.is_some())
            .finish()
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the paths, the
/// exclusions, whether to infer foreign keys, then the conventions.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let listed = |name: &str| -> Result<Option<Vec<String>>> {
        let label = format!("inputs.{name}");
        match inputs.get(name) {
            None => Ok(None),
            Some(Value::String(path)) => Ok(Some(vec![path.clone()])),
            Some(value) => strings(value, &label).map(Some).map_err(|error| invalid_paths(name, &error)),
        }
    };
    let paths = listed("paths")?;
    if let Some(paths) = &paths {
        check_paths(paths)?;
    }
    let exclude = listed("exclude")?.unwrap_or_default();
    check_exclude(&exclude)?;
    let infer_foreign_keys = match inputs.get("inferForeignKeys") {
        None => true,
        Some(Value::Bool(infer)) => *infer,
        Some(_) => {
            return Err(fail(
                "inputs.inferForeignKeys isn't true or false: set it to one of them, or leave it out to infer foreign keys",
                Some(Diagnostic::new("inputs.inferForeignKeys must be true or false")),
            ));
        }
    };
    let naming = conventions::read(inputs).map_err(|problems| anyhow::Error::from(problems.invalid()))?;
    Ok(Options {
        paths,
        exclude,
        infer_foreign_keys,
        naming: naming.map(Arc::new),
    })
}

/// That `paths` names at least one directory or file, each a nonempty string without NULs, as `inputs.paths` must (a
/// single path as a list of one). The files stage checks them so too.
pub(crate) fn check_paths(paths: &[String]) -> Result<()> {
    entries(paths, "paths")?;
    if paths.is_empty() {
        return Err(fail(
            "inputs.paths names nothing: name at least one directory or file, or leave it out to read every Go source",
            Some(Diagnostic::new("inputs.paths must name at least one directory or file")),
        ));
    }
    Ok(())
}

/// That each of `exclude` is a nonempty string without NULs, as `inputs.exclude`'s must be (a single path as a list of
/// one). The files stage checks them so too.
pub(crate) fn check_exclude(exclude: &[String]) -> Result<()> {
    entries(exclude, "exclude")
}

/// That each of `values` is a nonempty string without NULs, as an entry of the input `name` must be.
fn entries(values: &[String], name: &str) -> Result<()> {
    for value in values {
        text(&json!(value), &format!("inputs.{name}")).map_err(|error| invalid_paths(name, &error))?;
    }
    Ok(())
}

/// The failure of an input `name` (`paths` or `exclude`) that isn't a list of paths, for `error`.
fn invalid_paths(name: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(
        format!("inputs.{name} isn't a list of paths: name each directory or file, relative to the project"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
