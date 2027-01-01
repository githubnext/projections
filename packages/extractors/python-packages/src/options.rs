//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::Manager;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs, the part [`crate::projects_stage`] takes. The default reads the project at the repository's root,
/// the manager its files show and its `requirements*.txt`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: the project's directory, relative to the repository; `"."` for its root.
    pub root: String,
    /// `inputs.manager`: the manager whose files are read; `None` chooses it from the files ([`crate::manager`]).
    pub manager: Option<Manager>,
    /// `inputs.requirements` as written: the requirements files' globs, relative to the root; `None` reads the root's
    /// `requirements*.txt` and `requirements/*.txt`.
    pub requirements: Option<Vec<String>>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            manager: None,
            requirements: None,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.root`,
/// then `inputs.requirements`, then `inputs.manager`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    project_root(&root)?;
    let requirements = inputs
        .get("requirements")
        .map(|value| strings(value, "inputs.requirements"))
        .transpose()
        .map_err(|error| invalid_requirements(&error))?;
    if let Some(requirements) = &requirements {
        check_requirements(requirements)?;
    }
    let manager = match inputs.get("manager") {
        Some(_) => Some(manager_named(
            input(definition, "manager", None).map_err(|error| invalid_manager(&error))?,
        )?),
        None => None,
    };
    Ok(Options {
        root,
        manager,
        requirements,
    })
}

/// The project's directory `root` as a repository path (`""` for the repository's root), checked as `inputs.root` is.
/// The projects stage reads it so.
pub(crate) fn project_root(root: &str) -> Result<String> {
    text(&json!(root), "inputs.root")
        // A declared path separates its folders with `/` alone, on every system.
        .and_then(|root| projections_extractor_sdk::declared(root).and_then(|()| repository_path(root)))
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the project's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// That each of `requirements` is what an entry of `inputs.requirements` must be: a nonempty string without NULs, then
/// a path in the repository. The projects stage checks them so too.
pub(crate) fn check_requirements(requirements: &[String]) -> Result<()> {
    for requirement in requirements {
        text(&json!(requirement), "inputs.requirements").map_err(|error| invalid_requirements(&error))?;
    }
    for requirement in requirements {
        projections_extractor_sdk::declared(requirement)
            .and_then(|()| repository_path(requirement))
            .map_err(|error| invalid_requirements(&error))?;
    }
    Ok(())
}

/// The failure of an `inputs.requirements` that doesn't name requirements files, for `error`.
pub(crate) fn invalid_requirements(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.requirements isn't a list of requirements files: set it to paths or globs relative to inputs.root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.manager` that isn't a manager this extractor reads, for `error`.
fn invalid_manager(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.manager isn't a package manager this extractor reads: set it to uv, poetry, pdm or requirements",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The manager `name` names, as `inputs.manager` does.
fn manager_named(name: &str) -> Result<Manager> {
    match Manager::ALL.into_iter().find(|manager| manager.name() == name) {
        Some(manager) => Ok(manager),
        None => Err(invalid_manager(&anyhow::anyhow!(
            "inputs.manager must be uv, poetry, pdm or requirements, not {name}"
        ))),
    }
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}
