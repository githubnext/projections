//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: the files stage takes the schemas and the inflections ([`crate::files`]); with a snapshot,
/// [`crate::extract`] reads the pre-exported schema instead. The default reads the one application's own schema and
/// inflections.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.schemas` (or `inputs.schema`, a list of one), as written: the schema files to read, at least one; `None`
    /// reads the one application's own.
    pub schemas: Option<Vec<String>>,
    /// `inputs.inflections`: the inflections initializer to read; `None` reads the schema's application's own.
    pub inflections: Option<String>,
    /// `inputs.snapshot`: a pre-exported schema, read in place of the schema files.
    pub snapshot: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one. With
/// `inputs.snapshot` the others aren't read.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if let Some(snapshot) = inputs.get("snapshot") {
        return Ok(Options {
            snapshot: Some(
                text(snapshot, "inputs.snapshot")
                    .map_err(|error| {
                        fail(
                            "inputs.snapshot isn't a file's path: set it to the pre-exported schema's",
                            Some(Diagnostic::new(format!("{error:#}"))),
                        )
                    })?
                    .to_owned(),
            ),
            ..Options::default()
        });
    }
    let schemas = match inputs.get("schemas").or_else(|| inputs.get("schema")) {
        Some(Value::String(schema)) => Some(vec![schema.clone()]),
        Some(value) => Some(strings(value, "Rails schemas").map_err(|error| invalid_schemas(&error))?),
        None => None,
    };
    if let Some(schemas) = &schemas {
        check_schemas(schemas)?;
    }
    let inflections = inputs
        .get("inflections")
        .map(|value| text(value, "inputs.inflections").map(str::to_owned))
        .transpose()
        .map_err(|error| invalid_inflections(&error))?;
    Ok(Options {
        schemas,
        inflections,
        snapshot: None,
    })
}

/// That `schemas` names at least one schema file, each a nonempty string without NULs, as `inputs.schemas` must (a
/// single `inputs.schema` as a list of one). The files stage checks them so too.
pub(crate) fn check_schemas(schemas: &[String]) -> Result<()> {
    (|| {
        for schema in schemas {
            text(&json!(schema), "Rails schemas")?;
        }
        ensure!(!schemas.is_empty(), "inputs.schemas must name at least one schema file");
        Ok(())
    })()
    .map_err(|error| invalid_schemas(&error))
}

/// That `inflections` is what `inputs.inflections` must be: a nonempty string without NULs. The files stage checks it
/// so too.
pub(crate) fn check_inflections(inflections: &str) -> Result<()> {
    text(&json!(inflections), "inputs.inflections")
        .map(|_| ())
        .map_err(|error| invalid_inflections(&error))
}

/// The failure of an `inputs.schemas` (or `inputs.schema`) that doesn't name schema files, for `error`.
fn invalid_schemas(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.schemas doesn't name schema files: name each schema to read, such as db/schema.rb, or leave it out to find the application's",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.inflections` that doesn't name a file, for `error`.
fn invalid_inflections(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.inflections isn't a file's path: set it to the inflections initializer's, such as config/initializers/inflections.rb",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
