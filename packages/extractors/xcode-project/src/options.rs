//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stages make too, so a value given by hand is checked as its input is.

use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Diagnostic, fail, input, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: which projects to read ([`crate::projects`]), and how targets are read
/// ([`crate::targets`], [`crate::read_targets`]): the configuration whose settings name modules and whether to read
/// imports ([`crate::graph`] and [`crate::limitations`] take that too).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// `inputs.projects` as written: the `.xcodeproj` directories to read; `None` reads every one in the revision.
    pub projects: Option<Vec<String>>,
    /// `inputs.configuration`: the configuration whose settings name modules; `None` for each target's default.
    pub configuration: Option<String>,
    /// `inputs.imports`: whether to read the modules each target's Swift sources import.
    pub imports: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            projects: None,
            configuration: None,
            imports: true,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.imports`,
/// `inputs.configuration`, then `inputs.projects`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let imports = match inputs.get("imports") {
        None => true,
        Some(value) => value.as_bool().ok_or_else(|| {
            fail(
                "inputs.imports isn't true or false: set it to true or false",
                Some(Diagnostic::new("`inputs.imports` must be a boolean")),
            )
        })?,
    };
    let configuration = inputs
        .get("configuration")
        .map(|_| input(definition, "configuration", None).map(str::to_owned))
        .transpose()
        .map_err(invalid_configuration)?;
    let projects = inputs
        .get("projects")
        .map(|value| strings(value, "inputs.projects"))
        .transpose()
        .map_err(invalid_projects)?;
    if let Some(projects) = &projects {
        project_paths(projects)?;
    }
    Ok(Options {
        projects,
        configuration,
        imports,
    })
}

/// The `.xcodeproj` directories `projects` names, as `inputs.projects` must: at least one, each a nonempty string without
/// NULs naming a `.xcodeproj` directory, written with or without a trailing `/`.
pub(crate) fn project_paths(projects: &[String]) -> Result<Vec<String>> {
    if projects.is_empty() {
        return Err(invalid_projects(anyhow!(
            "`inputs.projects` must name at least one .xcodeproj directory"
        )));
    }
    projects
        .iter()
        .map(|path| {
            text(&json!(path), "inputs.projects").map_err(invalid_projects)?;
            let path = path.trim_end_matches('/').to_owned();
            if !path.ends_with(".xcodeproj") {
                return Err(invalid_projects(anyhow!(
                    "`inputs.projects` names .xcodeproj directories, not {path}"
                )));
            }
            Ok(path)
        })
        .collect()
}

/// That `configuration` is what `inputs.configuration` must be: a nonempty string without NULs.
pub(crate) fn check_configuration(configuration: Option<&str>) -> Result<()> {
    if let Some(configuration) = configuration {
        text(&json!(configuration), "inputs.configuration").map_err(invalid_configuration)?;
    }
    Ok(())
}

/// The failure of an `inputs.projects` that isn't a list of `.xcodeproj` directories, for `error`.
fn invalid_projects(error: anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.projects isn't a list of .xcodeproj directories: set it to the projects' paths, or leave it out to read every one",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.configuration` that isn't a build configuration's name, for `error`.
fn invalid_configuration(error: anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.configuration isn't a build configuration's name: set it to one, such as Debug, or leave it out",
        Some(Diagnostic::new(format!("{error:#}"))),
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
