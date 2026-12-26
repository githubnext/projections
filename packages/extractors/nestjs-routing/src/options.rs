//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: the files stage takes the sources, the applications stage the global prefix
/// ([`crate::files`], [`crate::applications`]). The default discovers the sources and reads each application's prefix
/// from its code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.sources` (a single selection as a list of one), as written: the files, folders and globs to read, at
    /// least one; `None` discovers them.
    pub sources: Option<Vec<String>>,
    /// `inputs.globalPrefix` as written: the global prefix every application has in place of its code's, none for `""`
    /// or `/` ([`global_prefix`]); `None` reads each application's from its code.
    pub global_prefix: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the sources, then
/// the global prefix.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let sources = match inputs.get("sources") {
        None => None,
        Some(Value::String(selection)) => Some(vec![selection.clone()]),
        Some(value) => Some(strings(value, "inputs.sources").map_err(|error| invalid_sources(&error))?),
    };
    if let Some(sources) = &sources {
        check_sources(sources)?;
    }
    let global_prefix = match inputs.get("globalPrefix") {
        None | Some(Value::Null) => None,
        Some(Value::String(prefix)) => Some(prefix.clone()),
        Some(_) => {
            return Err(fail(
                "inputs.globalPrefix isn't a string: set it to the prefix every route has, or leave it out to read it from the code",
                Some(Diagnostic::new("inputs.globalPrefix must be a string")),
            ));
        }
    };
    Ok(Options { sources, global_prefix })
}

/// That `sources` names at least one file, folder or glob, each a nonempty string without NULs, as `inputs.sources`
/// must (a single selection as a list of one). The files stage and [`crate::sources::select`] check them so too.
pub(crate) fn check_sources(sources: &[String]) -> Result<()> {
    for source in sources {
        text(&json!(source), "inputs.sources").map_err(|error| invalid_sources(&error))?;
    }
    if sources.is_empty() {
        return Err(fail(
            "inputs.sources names nothing: name at least one file, folder or glob, or leave it out to find the controllers",
            Some(Diagnostic::new("inputs.sources must name at least one file, folder or glob")),
        ));
    }
    Ok(())
}

/// The failure of an `inputs.sources` that isn't a list of files, folders and globs, for `error`.
fn invalid_sources(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.sources isn't a list of sources: name each file, folder or glob, relative to the project",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The global prefix `prefix` sets in place of the code's, as `inputs.globalPrefix` does: `None` without one,
/// `Some(None)` for none (`""` or slashes alone), else `Some(Some(prefix))`.
pub fn global_prefix(prefix: Option<&str>) -> Option<Option<String>> {
    let prefix = prefix?;
    Some((!prefix.trim_matches('/').is_empty()).then(|| prefix.to_owned()))
}
