//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is made
//! from: the only module that reads `inputs`, so no stage reads them while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs, which the files stage takes ([`crate::files`]). The default finds each application whose
/// composer.json requires laravel/framework, with its own migrations and schema dump.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.application` as written: the directory of the one application read; `None` finds every one.
    pub application: Option<String>,
    /// `inputs.paths` as written (a single string is a list of one): more directories of migrations, beside
    /// `database/migrations`.
    pub paths: Vec<String>,
    /// `inputs.dump` as written: the schema dump the application starts from; `None` finds it in `database/schema`.
    pub dump: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one:
/// `inputs.application`, `inputs.paths`, then `inputs.dump`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let named = |name: &str| -> Result<Option<String>> {
        let Some(value) = inputs.get(name) else { return Ok(None) };
        let label = format!("inputs.{name}");
        Ok(Some(text(value, &label).map_err(|error| invalid(&label, &error))?.to_owned()))
    };
    let application = named("application")?;
    let paths = match inputs.get("paths") {
        Some(Value::String(path)) => vec![path.clone()],
        Some(value) => strings(value, "inputs.paths").map_err(|error| invalid("inputs.paths", &error))?,
        None => Vec::new(),
    };
    check_paths(&paths)?;
    Ok(Options {
        application,
        paths,
        dump: named("dump")?,
    })
}

/// That the application, paths and dump are what their inputs must be, each a nonempty string without NULs. The files
/// stage checks them so too, before it reads anything.
pub(crate) fn check(application: Option<&str>, paths: &[String], dump: Option<&str>) -> Result<()> {
    if let Some(application) = application {
        text(&json!(application), "inputs.application").map_err(|error| invalid("inputs.application", &error))?;
    }
    check_paths(paths)?;
    if let Some(dump) = dump {
        text(&json!(dump), "inputs.dump").map_err(|error| invalid("inputs.dump", &error))?;
    }
    Ok(())
}

/// That `paths` are what `inputs.paths` must be: each a nonempty string without NULs.
fn check_paths(paths: &[String]) -> Result<()> {
    for path in paths {
        text(&json!(path), "inputs.paths").map_err(|error| invalid("inputs.paths", &error))?;
    }
    Ok(())
}

/// The failure of the input `label` (`inputs.application`, `inputs.paths` or `inputs.dump`) that isn't what it must
/// be, for `error`.
fn invalid(label: &str, error: &anyhow::Error) -> anyhow::Error {
    let summary = match label {
        "inputs.paths" => {
            "inputs.paths doesn't name directories: name the directories of more migrations, relative to the repository's root"
        }
        "inputs.dump" => {
            "inputs.dump isn't a file's path: set it to the schema dump to start from, such as database/schema/mysql-schema.sql"
        }
        _ => "inputs.application isn't a directory: set it to the Laravel application's directory, relative to the repository's root",
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}
