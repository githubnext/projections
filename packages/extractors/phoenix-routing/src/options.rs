//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};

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
        Some(value) => Some(strings(value, "inputs.router").map_err(|error| invalid_router(&error))?),
        None => None,
    };
    if let Some(router) = &router {
        check_router(router)?;
    }
    Ok(Options { router })
}

/// That `router` names at least one router file, each a nonempty string without NULs, as `inputs.router` must (a
/// single file as a list of one); the files stage checks it so too.
pub(crate) fn check_router(router: &[String]) -> Result<()> {
    (|| {
        for path in router {
            text(&json!(path), "inputs.router")?;
        }
        ensure!(!router.is_empty(), "inputs.router must name at least one router file");
        Ok(())
    })()
    .map_err(|error| invalid_router(&error))
}

/// The failure of an `inputs.router` that doesn't name router files, for `error`.
fn invalid_router(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.router doesn't name router files: name each router to read, such as lib/shop_web/router.ex, or leave it out to find them",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
