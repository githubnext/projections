//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the assets stage is
//! made with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stage and the helpers that take these values make too, so a value given by hand is checked as its input is.

use crate::failure::failing;
use anyhow::{Result, anyhow};
use projections_extractor_dotnet_support::invalid_dotnet;
use projections_extractor_sdk::{Context, declared, input, strings, text};
use serde_json::{Value, json};

/// The `dotnet` a definition without `inputs.dotnet` restores with.
pub const DEFAULT_DOTNET: &str = "dotnet";

/// The summary of an `inputs.assetsPaths` that doesn't name assets files.
pub(crate) const ASSETS_PATHS: &str = "inputs.assetsPaths isn't a list of assets files: set it to the project.assets.json files to read";

/// The summary of an `inputs.projects` that doesn't name project files.
pub(crate) const PROJECTS: &str = "inputs.projects isn't a list of project files: set it to the .NET projects to restore";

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

impl Options {
    /// Whether a restore with these options reads a project outside the definition's project: one of `inputs.projects`
    /// that, with its `.` and `..` steps resolved by its text as the restore resolves it
    /// ([`projections_extractor_sdk::project_path`], at the platform's separators), still climbs out of where it starts
    /// (`../Shared/Shared.csproj`, `sub/../../Shared/Shared.csproj`). Restoring it can read shared build files anywhere
    /// above it, such as a `Directory.Packages.props`. An import reads only the assets files it names.
    pub fn restores_beyond_project(&self) -> bool {
        match &self.assets {
            // Checked projects are relative and hold no NUL, so resolving one from the root fails only when it climbs.
            Assets::Restore {
                projects: Some(projects), ..
            } => projects
                .iter()
                .any(|project| projections_extractor_sdk::project_path("", project).is_err()),
            Assets::Restore { projects: None, .. } | Assets::Import(_) => false,
        }
    }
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
        let paths = strings(declared, "inputs.assetsPaths").map_err(|error| failing(ASSETS_PATHS, None, error))?;
        check_assets_paths(&paths)?;
        return Ok(Options {
            assets: Assets::Import(paths),
        });
    }
    let projects = inputs
        .get("projects")
        .map(|value| strings(value, "inputs.projects"))
        .transpose()
        .map_err(|error| failing(PROJECTS, None, error))?;
    if let Some(projects) = &projects {
        check_projects(projects)?;
    }
    let dotnet = input(definition, "dotnet", Some(DEFAULT_DOTNET))
        .map_err(invalid_dotnet)?
        .to_owned();
    Ok(Options {
        assets: Assets::Restore { projects, dotnet },
    })
}

/// That `paths` are what `inputs.assetsPaths` must be: at least one assets file, each a nonempty string without NULs,
/// with `/` as its only separator.
pub(crate) fn check_assets_paths(paths: &[String]) -> Result<()> {
    for path in paths {
        text(&json!(path), "inputs.assetsPaths").map_err(|error| failing(ASSETS_PATHS, None, error))?;
        declared(path).map_err(|error| failing(ASSETS_PATHS, None, error))?;
        if rooted(path) {
            return Err(failing(
                ASSETS_PATHS,
                None,
                anyhow!("inputs.assetsPaths names files relative to the project, not {path}"),
            ));
        }
    }
    if paths.is_empty() {
        return Err(failing(
            ASSETS_PATHS,
            None,
            anyhow!("inputs.assetsPaths must name at least one assets file"),
        ));
    }
    Ok(())
}

/// That `projects` are what `inputs.projects` must be: at least one project file, each a nonempty string without NULs,
/// relative to the project, with `/` as its only separator.
pub(crate) fn check_projects(projects: &[String]) -> Result<()> {
    for project in projects {
        text(&json!(project), "inputs.projects").map_err(|error| failing(PROJECTS, None, error))?;
        declared(project).map_err(|error| failing(PROJECTS, None, error))?;
        if rooted(project) {
            return Err(failing(
                PROJECTS,
                None,
                anyhow!("inputs.projects names files relative to the project, not {project}"),
            ));
        }
    }
    if projects.is_empty() {
        return Err(failing(
            PROJECTS,
            None,
            anyhow!("inputs.projects must name at least one project file"),
        ));
    }
    Ok(())
}

/// That `dotnet` is what `inputs.dotnet` must be: a nonempty string without NULs.
pub(crate) fn check_dotnet(dotnet: &str) -> Result<()> {
    text(&json!(dotnet), "inputs.dotnet").map_err(invalid_dotnet)?;
    Ok(())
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

/// Whether `path` starts at a root (`/tmp/x`), or on Windows a share (`\\share\x`) or holds a `:` in any segment (a
/// drive, `C:\x` or `src/D:cache`), so it can't be relative to the project: as the SDK's paths read it, where `:` and
/// `\` are a file name's own elsewhere.
fn rooted(path: &str) -> bool {
    path.starts_with('/') || (cfg!(windows) && (path.starts_with('\\') || path.contains(':')))
}
