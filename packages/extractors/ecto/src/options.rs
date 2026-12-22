//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs. The default reads every `lib` directory's schemas and every `priv/<repo>/migrations`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.paths`: the directories and files whose schemas are read, at least one, the part [`crate::files`]
    /// takes; `None` reads every `lib` directory's.
    pub paths: Option<Vec<String>>,
    /// `inputs.migrations`: the migration directories to apply, the part [`crate::migrations`] takes; `None` finds
    /// every `priv/<repo>/migrations`, and an empty list (`false`, or `[]`) applies none.
    pub migrations: Option<Vec<String>>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let paths = match inputs.get("paths") {
        None => None,
        Some(Value::String(path)) => Some(vec![path.clone()]),
        Some(value) => Some(strings(value, "inputs.paths").map_err(|error| invalid_paths(&error))?),
    };
    if let Some(paths) = &paths {
        check_paths(paths)?;
    }
    let migrations = match inputs.get("migrations") {
        None | Some(Value::Bool(true)) => None,
        Some(Value::Bool(false)) => Some(vec![]),
        Some(Value::String(directory)) => Some(vec![directory.clone()]),
        Some(value) => Some(strings(value, "inputs.migrations").map_err(|error| invalid_migrations(&error))?),
    };
    if let Some(directories) = &migrations {
        check_migrations(directories)?;
    }
    Ok(Options { paths, migrations })
}

/// That `paths` names at least one directory or file, each a nonempty string, as `inputs.paths` must (a single path
/// as a list of one); the files stage checks it too.
pub(crate) fn check_paths(paths: &[String]) -> Result<()> {
    (|| {
        ensure!(!paths.is_empty(), "inputs.paths must name at least one directory or file");
        entries(paths, "inputs.paths")
    })()
    .map_err(|error| invalid_paths(&error))
}

/// That each of `directories` is a nonempty string, as `inputs.migrations`' must be (a single directory as a list of
/// one); none applies no migrations. The migrations stage checks it too.
pub(crate) fn check_migrations(directories: &[String]) -> Result<()> {
    entries(directories, "inputs.migrations").map_err(|error| invalid_migrations(&error))
}

/// The failure of an `inputs.paths` that doesn't name directories and files, for `error`.
fn invalid_paths(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.paths doesn't name directories or files: name those to read schemas from, or leave it out to read every lib directory",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.migrations` that doesn't name directories, for `error`.
fn invalid_migrations(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.migrations doesn't name directories: name the migration directories to apply, or set it to false to apply none",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// That each of `values` is a nonempty string without NULs, as an entry of the input `label` must be.
fn entries(values: &[String], label: &str) -> Result<()> {
    for value in values {
        text(&json!(value), label)?;
    }
    Ok(())
}
