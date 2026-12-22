//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, text};
use serde_json::{Value, json};

/// The built-in's inputs. The default reads every application whose composer.json requires laravel/framework.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.application`: the one application's directory, as written, the part [`crate::applications`] takes;
    /// `None` finds every application.
    pub application: Option<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let application = match definition["inputs"].get("application") {
        Some(value) => Some(
            text(value, "inputs.application")
                .map_err(|error| invalid_application(&error))?
                .to_owned(),
        ),
        None => None,
    };
    application.as_deref().map(application_root).transpose()?;
    Ok(Options { application })
}

/// The directory `application` names, as the applications stage reads it: `""` for the project's root, else the
/// directory and a `/`, its leading `./` and its slashes trimmed. One that isn't a nonempty string without NULs fails
/// as `inputs.application` does.
pub(crate) fn application_root(application: &str) -> Result<String> {
    let value = json!(application);
    let root = text(&value, "inputs.application")
        .map_err(|error| invalid_application(&error))?
        .trim_matches('/')
        .trim_start_matches("./");
    Ok(if root.is_empty() || root == "." {
        String::new()
    } else {
        format!("{root}/")
    })
}

/// The failure of an `inputs.application` that doesn't name a directory, for `error`.
fn invalid_application(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.application isn't a directory: set it to the Laravel application's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
