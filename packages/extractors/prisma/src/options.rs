//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::conventions::{self, Field};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};
use std::fmt;
use std::sync::Arc;

/// The built-in's inputs: the files stage takes the schemas ([`crate::files`]), the conventions stage the conventions
/// ([`crate::conventions()`]); with a snapshot, [`crate::extract`] reads the pre-exported schema instead. The default
/// reads every `.prisma` file and draws no conventions.
#[derive(Clone, Default)]
pub struct Options {
    /// `inputs.schemas` (or `inputs.schema`, a list of one), as written: the schema files and folders to read, at
    /// least one; `None` reads every `.prisma` file.
    pub schemas: Option<Vec<String>>,
    /// `inputs.conventions`' fields, read and checked ([`conventions::read`]).
    pub conventions: Arc<[Field]>,
    /// `inputs.snapshot`: a pre-exported schema, read in place of the schema files.
    pub snapshot: Option<String>,
}

impl fmt::Debug for Options {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let conventions: Vec<&str> = self.conventions.iter().map(|field| field.key.as_str()).collect();
        formatter
            .debug_struct("Options")
            .field("schemas", &self.schemas)
            .field("conventions", &conventions)
            .field("snapshot", &self.snapshot)
            .finish()
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the schemas, then
/// the conventions. With `inputs.snapshot` the others aren't read.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if let Some(snapshot) = inputs.get("snapshot") {
        return Ok(Options {
            snapshot: Some(
                text(snapshot, "inputs.snapshot")
                    .map_err(|error| {
                        fail(
                            "inputs.snapshot isn't a file: set it to the pre-exported schema's path",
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
        Some(value) => Some(strings(value, "Prisma schemas").map_err(|error| invalid_schemas(&error))?),
        None => None,
    };
    if let Some(schemas) = &schemas {
        check_schemas(schemas)?;
    }
    let fields = conventions::read(inputs).map_err(|problems| anyhow::Error::from(problems.invalid()))?;
    Ok(Options {
        schemas,
        conventions: fields.into(),
        snapshot: None,
    })
}

/// That `schemas` names at least one schema file or folder, each a nonempty string without NULs, as `inputs.schemas`
/// must (a single `inputs.schema` as a list of one). The files stage and [`crate::schema_files`] check them so too.
pub(crate) fn check_schemas(schemas: &[String]) -> Result<()> {
    for schema in schemas {
        text(&json!(schema), "Prisma schemas").map_err(|error| invalid_schemas(&error))?;
    }
    if schemas.is_empty() {
        return Err(fail(
            "inputs.schemas names no schema: name a schema file or folder, or leave it out to read every .prisma file",
            Some(Diagnostic::new("inputs.schemas is an empty list")),
        ));
    }
    Ok(())
}

/// The failure of an `inputs.schema` or `inputs.schemas` that doesn't name schema files, for `error`.
fn invalid_schemas(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.schemas isn't a list of schema paths: name each schema file or folder, relative to the project",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
