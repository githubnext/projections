//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the assets stage is
//! made with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stage and the helpers that take these values make too, so a value given by hand is checked as its input is.

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, input, strings, text};
use serde_json::{Value, json};

/// The `dotnet` a definition without `inputs.dotnet` restores with.
pub const DEFAULT_DOTNET: &str = "dotnet";

/// How the assets are read: the assets files a definition names, or each project restored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assets {
    /// `inputs.assetsPaths` as written: the assets files to import ([`crate::import`]).
    Import(Vec<String>),
    /// Each project restored with `dotnet` ([`crate::restore`], with trust): `inputs.projects` as written, `None` for
    /// every project file, and `inputs.dotnet`.
    Restore { projects: Option<Vec<String>>, dotnet: String },
}

/// The built-in's inputs, which the assets stage takes ([`crate::assets`]). The default restores every project with
/// `dotnet` on `PATH`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub assets: Assets,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            assets: Assets::Restore {
                projects: None,
                dotnet: DEFAULT_DOTNET.to_owned(),
            },
        }
    }
}

/// Whether a definition with `inputs` requires `--trust`: importing assets reads files; restoring runs the
/// repository's NuGet configuration and MSBuild.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("assetsPaths").is_none()
}

/// That the run `cx` examines is trusted when its definition restores: checked before the inputs are read, as the
/// restore checks it before it reads them.
pub(crate) fn require_trust(cx: &Context) -> Result<()> {
    if requires_trust(&cx.definition()["inputs"]) {
        cx.require_trust()?;
    }
    Ok(())
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.assetsPaths`
/// alone when it's given, else `inputs.projects`, then `inputs.dotnet`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if let Some(declared) = inputs.get("assetsPaths") {
        let paths = strings(declared, "inputs.assetsPaths")?;
        check_assets_paths(&paths)?;
        return Ok(Options {
            assets: Assets::Import(paths),
        });
    }
    let projects = inputs.get("projects").map(|value| strings(value, "inputs.projects")).transpose()?;
    if let Some(projects) = &projects {
        check_projects(projects)?;
    }
    let dotnet = input(definition, "dotnet", Some(DEFAULT_DOTNET))?.to_owned();
    Ok(Options {
        assets: Assets::Restore { projects, dotnet },
    })
}

/// That `paths` are what `inputs.assetsPaths` must be: at least one assets file, each a nonempty string without NULs.
pub(crate) fn check_assets_paths(paths: &[String]) -> Result<()> {
    for path in paths {
        text(&json!(path), "inputs.assetsPaths")?;
    }
    ensure!(!paths.is_empty(), "inputs.assetsPaths must name at least one assets file");
    Ok(())
}

/// That `projects` are what `inputs.projects` must be: at least one project file, each a nonempty string without NULs.
pub(crate) fn check_projects(projects: &[String]) -> Result<()> {
    for project in projects {
        text(&json!(project), "inputs.projects")?;
    }
    ensure!(!projects.is_empty(), "inputs.projects must name at least one project file");
    Ok(())
}

/// That `dotnet` is what `inputs.dotnet` must be: a nonempty string without NULs.
pub(crate) fn check_dotnet(dotnet: &str) -> Result<()> {
    text(&json!(dotnet), "inputs.dotnet")?;
    Ok(())
}
