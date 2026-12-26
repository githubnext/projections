//! The built-in's inputs, read once from the definition ([`options()`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stages make too, so a value given by hand is checked as its input is. (The crate root's `Options` is the routing
//! DSL's keyword options, [`crate::mapper`]'s; these are the definition's.)

use crate::failure::failing;
use anyhow::{Result, anyhow};
use projections_extractor_sdk::{strings, text};
use serde_json::{Value, json};

/// The built-in's inputs, which the files stage takes ([`crate::files`]). The default finds each application's routes
/// file, with the inflections initializer beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.routes` as written (a single path as a list of one): the routes files to read; `None` finds every
    /// application's `config/routes.rb`.
    pub routes: Option<Vec<String>>,
    /// `inputs.inflections` as written: the inflections initializer every application's resources are named with;
    /// `None` reads each application's `config/initializers/inflections.rb`.
    pub inflections: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.routes`,
/// then `inputs.inflections`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let routes = match inputs.get("routes") {
        None => None,
        Some(Value::String(path)) => Some(vec![path.clone()]),
        Some(value) => Some(strings(value, "inputs.routes").map_err(invalid_routes)?),
    };
    if let Some(routes) = &routes {
        check_routes(routes)?;
    }
    let inflections = inputs
        .get("inflections")
        .map(|value| Ok::<_, anyhow::Error>(text(value, "inputs.inflections")?.to_owned()))
        .transpose()
        .map_err(invalid_inflections)?;
    Ok(Options { routes, inflections })
}

/// That `routes` are what `inputs.routes` must be: at least one routes file, each a nonempty string without NULs.
pub(crate) fn check_routes(routes: &[String]) -> Result<()> {
    for path in routes {
        text(&json!(path), "inputs.routes").map_err(invalid_routes)?;
    }
    if routes.is_empty() {
        return Err(invalid_routes(anyhow!("inputs.routes must name at least one routes file")));
    }
    Ok(())
}

/// That `inflections` is what `inputs.inflections` must be: a nonempty string without NULs.
pub(crate) fn check_inflections(inflections: Option<&str>) -> Result<()> {
    if let Some(inflections) = inflections {
        text(&json!(inflections), "inputs.inflections").map_err(invalid_inflections)?;
    }
    Ok(())
}

/// The failure of an `inputs.routes` that doesn't name routes files, for `error`.
fn invalid_routes(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.routes doesn't name routes files: name each routes file to read, such as config/routes.rb, or leave it out to find them",
        None,
        error,
    )
}

/// The failure of an `inputs.inflections` that isn't a file's path, for `error`.
fn invalid_inflections(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.inflections isn't a file's path: set it to the inflections initializer's, such as config/initializers/inflections.rb",
        None,
        error,
    )
}
