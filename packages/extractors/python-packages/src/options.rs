//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::Manager;
use anyhow::{Result, bail};
use projections_extractor_sdk::{input, repository_path, strings, text};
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
    let root = input(definition, "root", Some("."))?.to_owned();
    project_root(&root)?;
    let requirements = inputs
        .get("requirements")
        .map(|value| strings(value, "inputs.requirements"))
        .transpose()?;
    if let Some(requirements) = &requirements {
        check_requirements(requirements)?;
    }
    let manager = match inputs.get("manager") {
        Some(_) => Some(manager_named(input(definition, "manager", None)?)?),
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
    repository_path(text(&json!(root), "inputs.root")?)
}

/// That each of `requirements` is what an entry of `inputs.requirements` must be: a nonempty string without NULs, then
/// a path in the repository. The projects stage checks them so too.
pub(crate) fn check_requirements(requirements: &[String]) -> Result<()> {
    for requirement in requirements {
        text(&json!(requirement), "inputs.requirements")?;
    }
    for requirement in requirements {
        repository_path(requirement)?;
    }
    Ok(())
}

/// The manager `name` names, as `inputs.manager` does.
fn manager_named(name: &str) -> Result<Manager> {
    match Manager::ALL.into_iter().find(|manager| manager.name() == name) {
        Some(manager) => Ok(manager),
        None => bail!("inputs.manager must be uv, poetry, pdm or requirements, not {name}"),
    }
}
