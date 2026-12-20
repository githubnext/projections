//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::strings;
use serde_json::Value;

/// The built-in's inputs. The default reads every application's router.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.router`: the router files to read, at least one, the part [`crate::files`] takes; `None` finds every
    /// application's.
    pub router: Option<Vec<String>>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let router = match definition["inputs"].get("router") {
        Some(Value::String(path)) => Some(vec![path.clone()]),
        Some(value) => Some(strings(value, "inputs.router")?),
        None => None,
    };
    if let Some(router) = &router {
        some_router(router)?;
    }
    Ok(Options { router })
}

/// That `router` names at least one router file, as `inputs.router` must, and the files stage checks too.
pub(crate) fn some_router(router: &[String]) -> Result<()> {
    ensure!(!router.is_empty(), "inputs.router must name at least one router file");
    Ok(())
}
