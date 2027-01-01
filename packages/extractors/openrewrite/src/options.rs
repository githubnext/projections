//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stages and the helpers that take these values make too, so a value given by hand is checked as its input is.

use crate::failure::failing;
use crate::{Detail, Drawing};
use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Context, object, strings, text};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The built-in's inputs: the tables stage takes the tables and the root ([`crate::tables`]), the uses stage the detail,
/// the packages and the root ([`crate::uses_stage`]), and the dependencies stage the projects
/// ([`crate::dependencies_stage`]). The default finds the tables, draws packages, keeps every package and reads the
/// tables' source paths from the repository's root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.tables` as written (a single path as a list of one): the directories and `.csv` files to read; `None`
    /// finds them.
    pub tables: Option<Vec<String>>,
    /// `inputs.detail`.
    pub detail: Detail,
    /// `inputs.packages` as written: the package prefixes to keep; empty keeps every package.
    pub packages: Vec<String>,
    /// `inputs.projects`: build project names (as `DependenciesInUse` reports them) to module directories.
    pub projects: BTreeMap<String, String>,
    /// `inputs.root` as written: the project-relative directory the tables' source paths are relative to; `None` is the
    /// repository's root.
    pub root: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            tables: None,
            detail: Detail::Package,
            packages: Vec::new(),
            projects: BTreeMap::new(),
            root: None,
        }
    }
}

impl Options {
    /// How these options draw the tables from the revision `cx` examines (a [`Drawing`]): the detail, the package
    /// prefixes as the uses stage keeps them (`org.junit.*` keeps `org.junit.jupiter`), the project mappings, `cx`'s
    /// project and where the tables' source paths start ([`source_root`]), each checked as its input is, in the order
    /// [`options`] reads them. A team's stage that draws with the definition's settings uses it; [`crate::drawing`] is
    /// the default drawing for a root, without them.
    pub fn drawing(&self, cx: &Context) -> Result<Drawing> {
        let root = source_root(cx, self.root.as_deref())?;
        let packages = packages(&self.packages)?;
        check_projects(&self.projects)?;
        Ok(Drawing {
            detail: self.detail,
            packages,
            projects: self.projects.clone(),
            project: cx.project().to_owned(),
            root,
        })
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.root`,
/// `inputs.detail`, `inputs.packages`, `inputs.projects`, then `inputs.tables`. Where the root is, in the repository, is
/// the stages' to resolve ([`source_root`]).
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let root = inputs
        .get("root")
        .map(|root| Ok::<_, anyhow::Error>(text(root, "inputs.root")?.to_owned()))
        .transpose()
        .map_err(invalid_root)?;
    let detail = match inputs.get("detail").map(|value| text(value, "inputs.detail")).transpose() {
        Ok(None) => Detail::Package,
        Ok(Some(name)) => detail(name)?,
        Err(error) => return Err(failing(DETAIL, None, error)),
    };
    let packages = match inputs.get("packages") {
        None => Vec::new(),
        Some(value) => strings(value, "inputs.packages").map_err(invalid_packages)?,
    };
    let mut projects = BTreeMap::new();
    if let Some(value) = inputs.get("projects") {
        let read = |projects: &mut BTreeMap<String, String>| -> Result<()> {
            for (name, directory) in object(value, "inputs.projects")? {
                projects.insert(name.clone(), text(directory, &format!("inputs.projects.{name}"))?.to_owned());
            }
            Ok(())
        };
        read(&mut projects).map_err(invalid_projects)?;
    }
    let tables = match inputs.get("tables") {
        None => None,
        Some(Value::String(path)) => Some(vec![path.clone()]),
        Some(value) => Some(strings(value, "inputs.tables").map_err(invalid_tables)?),
    };
    if let Some(tables) = &tables {
        check_tables(tables)?;
    }
    Ok(Options {
        tables,
        detail,
        packages,
        projects,
        root,
    })
}

/// The detail `name` names, as `inputs.detail` does.
fn detail(name: &str) -> Result<Detail> {
    match name {
        "package" => Ok(Detail::Package),
        "type" => Ok(Detail::Type),
        other => Err(failing(DETAIL, None, anyhow!("inputs.detail must be package or type, not {other}"))),
    }
}

/// That `tables` are what `inputs.tables` must be: at least one directory or `.csv` file, each a nonempty string
/// without NULs.
pub(crate) fn check_tables(tables: &[String]) -> Result<()> {
    for path in tables {
        text(&json!(path), "inputs.tables").map_err(invalid_tables)?;
    }
    if tables.is_empty() {
        return Err(invalid_tables(anyhow!(
            "inputs.tables must name at least one directory or .csv file"
        )));
    }
    Ok(())
}

/// The package prefixes `packages` keep, as `inputs.packages`' are read: each a nonempty string without NULs, without a
/// trailing `.*` or `.`.
pub(crate) fn packages(packages: &[String]) -> Result<Vec<String>> {
    packages
        .iter()
        .map(|prefix| {
            text(&json!(prefix), "inputs.packages").map_err(invalid_packages)?;
            Ok(prefix.trim_end_matches(".*").trim_end_matches('.').to_owned())
        })
        .collect()
}

/// That `projects`' directories are what `inputs.projects`' must be: each a nonempty string without NULs.
pub(crate) fn check_projects(projects: &BTreeMap<String, String>) -> Result<()> {
    for (name, directory) in projects {
        text(&json!(directory), &format!("inputs.projects.{name}")).map_err(invalid_projects)?;
    }
    Ok(())
}

/// Where the tables' `sourceFile` paths start, repository-relative (empty for the repository's root): `root`
/// ([`Options::root`]), relative to the project, else the repository's root. OpenRewrite's Maven and Gradle plugins
/// write each source file's path relative to the Git repository's root, wherever the build started, and Moderne's
/// exports do too, so a definition in a subdirectory reads them as they are; `root` is for tables whose paths start
/// elsewhere. It's checked as `inputs.root` is.
pub fn source_root(cx: &Context, root: Option<&str>) -> Result<String> {
    let Some(root) = root else {
        return Ok(String::new());
    };
    text(&json!(root), "inputs.root")
        .and_then(|root| {
            cx.repository_path(root)
                .map_err(|error| anyhow!("inputs.root must stay within the repository: {error}"))
        })
        .map_err(invalid_root)
}

/// The summary of an `inputs.detail` that isn't a level of detail.
const DETAIL: &str = "inputs.detail isn't a level of detail: set it to package or type";

/// The failure of an `inputs.root` that isn't a directory in the repository, for `error`.
fn invalid_root(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.root isn't a directory in the repository: set it to where the tables' source paths start, relative to the project",
        None,
        error,
    )
}

/// The failure of an `inputs.packages` that isn't a list of package prefixes, for `error`.
fn invalid_packages(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.packages isn't a list of packages: set it to the package prefixes to draw",
        None,
        error,
    )
}

/// The failure of an `inputs.projects` that isn't a map of build projects to directories, for `error`.
fn invalid_projects(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.projects isn't a map of build projects to directories: fix the entry the first error names",
        None,
        error,
    )
}

/// The failure of an `inputs.tables` that isn't a list of tables, for `error`.
fn invalid_tables(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.tables isn't a list of tables: set it to the directories or .csv files of OpenRewrite's data tables",
        None,
        error,
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_inputs_and_rejects_invalid_ones() {
        let inputs = json!({"detail": "type", "packages": ["org.junit.*", "org.mockito."], "projects": {"Larkspur Core": "larkspur-core"}});
        let options = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(options.detail, Detail::Type);
        assert_eq!(packages(&options.packages).unwrap(), ["org.junit", "org.mockito"]);
        assert_eq!(options.projects["Larkspur Core"], "larkspur-core");
        assert!(super::options(&json!({"inputs": {"detail": "method"}})).is_err());
        assert!(super::options(&json!({"inputs": {"projects": ["x"]}})).is_err());
    }
}
