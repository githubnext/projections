//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stages make too, so a value given by hand is checked as its input is.

use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{input, strings, text};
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
        Some(value) => value.as_bool().context("`inputs.imports` must be a boolean")?,
    };
    let configuration = inputs
        .get("configuration")
        .map(|_| input(definition, "configuration", None).map(str::to_owned))
        .transpose()?;
    let projects = inputs.get("projects").map(|value| strings(value, "inputs.projects")).transpose()?;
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
    ensure!(
        !projects.is_empty(),
        "`inputs.projects` must name at least one .xcodeproj directory"
    );
    projects
        .iter()
        .map(|path| {
            text(&json!(path), "inputs.projects")?;
            let path = path.trim_end_matches('/').to_owned();
            ensure!(
                path.ends_with(".xcodeproj"),
                "`inputs.projects` names .xcodeproj directories, not {path}"
            );
            Ok(path)
        })
        .collect()
}

/// That `configuration` is what `inputs.configuration` must be: a nonempty string without NULs.
pub(crate) fn check_configuration(configuration: Option<&str>) -> Result<()> {
    if let Some(configuration) = configuration {
        text(&json!(configuration), "inputs.configuration")?;
    }
    Ok(())
}
