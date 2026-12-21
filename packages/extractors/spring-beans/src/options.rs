//! The definition's inputs, read once ([`options`]) into the typed [`Options`]: which project to build, with which
//! build, which beans to keep and the properties the application starts with. The only module that reads `inputs`, so
//! nothing reads them while it runs; the checks here are the ones [`Application::read`] and the stages make too, so a
//! value given by hand is checked as its input is.

use crate::constants::WITHOUT_SERVICES;
use crate::toolchain::{Build, detect};
use anyhow::{Context as _, Result, bail, ensure};
use projections_extractor_sdk::{Context, input, object, path, strings, text};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Which beans the extraction keeps (`inputs.include`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Include {
    /// Beans defined in the application's packages, plus the beans they inject.
    #[default]
    Application,
    /// Every bean, including Spring's infrastructure.
    All,
}

impl Include {
    /// Its name in `inputs.include` and in the extraction's metadata.
    pub fn name(self) -> &'static str {
        match self {
            Include::Application => "application",
            Include::All => "all",
        }
    }
}

/// The definition's inputs, as written: the select and metadata stages take which beans to keep and the properties
/// ([`crate::select`], [`crate::metadata`]); [`Application::read`] the project, build, main class and properties the
/// helper runs with. With a snapshot, the others aren't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.snapshot`: a pre-exported extraction, read in place of running the application.
    pub snapshot: Option<String>,
    /// `inputs.project`: the application's project directory, relative to the project examined.
    pub project: String,
    /// `inputs.build`; `None` detects it from the project.
    pub build: Option<Build>,
    /// `inputs.include`: which beans the extraction keeps.
    pub include: Include,
    /// `inputs.mainClass`, or none to find the one `@SpringBootApplication` class with a main method.
    pub main_class: Option<String>,
    /// `inputs.properties`: properties the application starts with, over [`WITHOUT_SERVICES`].
    pub properties: BTreeMap<String, String>,
    /// `inputs.profiles`: the profiles it starts with, as `spring.profiles.active`.
    pub profiles: Option<Vec<String>>,
}

impl Default for Options {
    /// The options of a definition without inputs: the project at the root, its build detected.
    fn default() -> Self {
        Options {
            snapshot: None,
            project: ".".to_owned(),
            build: None,
            include: Include::Application,
            main_class: None,
            properties: BTreeMap::new(),
            profiles: None,
        }
    }
}

impl Options {
    /// Every property the application starts with: [`WITHOUT_SERVICES`], then `properties` and `profiles` (as
    /// `spring.profiles.active`) over them.
    pub fn effective_properties(&self) -> BTreeMap<String, String> {
        effective_properties(&self.properties, self.profiles.as_deref())
    }
}

/// [`WITHOUT_SERVICES`], then `properties` and `profiles` (as `spring.profiles.active`) over them.
pub fn effective_properties(properties: &BTreeMap<String, String>, profiles: Option<&[String]>) -> BTreeMap<String, String> {
    let mut effective = without_services();
    effective.extend(properties.iter().map(|(name, value)| (name.clone(), value.clone())));
    if let Some(profiles) = profiles {
        effective.insert("spring.profiles.active".into(), profiles.join(","));
    }
    effective
}

/// [`WITHOUT_SERVICES`], by name.
pub fn without_services() -> BTreeMap<String, String> {
    WITHOUT_SERVICES
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

/// Each of [`WITHOUT_SERVICES`] that `properties` (the effective properties) override, as `name=value`, in their order.
pub fn overridden(properties: &BTreeMap<String, String>) -> Vec<String> {
    WITHOUT_SERVICES
        .iter()
        .filter_map(|(name, default)| {
            let effective = properties.get(*name)?;
            (effective != default).then(|| format!("{name}={effective}"))
        })
        .collect()
}

/// Whether a definition with `inputs` requires `--trust`: a snapshot is read; anything else runs the application.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("snapshot").is_none()
}

/// That the run `cx` examines is trusted when its definition runs the application: checked before the inputs are read,
/// as the application's run checks it before it reads them.
pub(crate) fn require_trust(cx: &Context) -> Result<()> {
    if requires_trust(&cx.definition()["inputs"]) {
        cx.require_trust()?;
    }
    Ok(())
}

/// The definition's inputs, failing as the built-in does on an invalid one: `inputs.snapshot` alone when it's given,
/// else `inputs.project`, `inputs.build`, `inputs.include`, `inputs.properties`, `inputs.profiles`, then
/// `inputs.mainClass`. Whether the project is in the revision, and the build it has, are [`Application::read`]'s.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if inputs.get("snapshot").is_some() {
        return Ok(Options {
            snapshot: Some(input(definition, "snapshot", None)?.to_owned()),
            ..Options::default()
        });
    }
    let project = input(definition, "project", Some("."))?.to_owned();
    let build = match inputs.get("build") {
        None => None,
        Some(_) => Some(build(input(definition, "build", None)?)?),
    };
    let include = match input(definition, "include", Some("application"))? {
        "application" => Include::Application,
        "all" => Include::All,
        _ => bail!("inputs.include must be application or all"),
    };
    let mut properties = BTreeMap::new();
    if let Some(value) = inputs.get("properties") {
        for (name, value) in object(value, "inputs.properties")? {
            let value = value
                .as_str()
                .with_context(|| format!("inputs.properties.{name} must be a string"))?;
            check_property(name, value)?;
            properties.insert(name.clone(), value.to_owned());
        }
    }
    let profiles = inputs.get("profiles").map(|value| strings(value, "inputs.profiles")).transpose()?;
    let main_class = match inputs.get("mainClass") {
        None => None,
        Some(_) => Some(input(definition, "mainClass", None)?.to_owned()),
    };
    Ok(Options {
        snapshot: None,
        project,
        build,
        include,
        main_class,
        properties,
        profiles,
    })
}

/// The build `name` names, as `inputs.build` does.
fn build(name: &str) -> Result<Build> {
    match name {
        "gradle" => Ok(Build::Gradle),
        "maven" => Ok(Build::Maven),
        other => bail!("inputs.build must be gradle or maven, not {other}"),
    }
}

/// That the property `name` set to `value` is what `inputs.properties` must map: a property name to a single-line value.
fn check_property(name: &str, value: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && !name.contains(['=', '\n']) && !value.contains('\n'),
        "inputs.properties must map property names to single-line values"
    );
    Ok(())
}

/// That `properties` and `profiles` are what `inputs.properties` and `inputs.profiles` must be.
pub(crate) fn check_properties(properties: &BTreeMap<String, String>, profiles: Option<&[String]>) -> Result<()> {
    for (name, value) in properties {
        check_property(name, value)?;
    }
    for profile in profiles.into_iter().flatten() {
        text(&json!(profile), "inputs.profiles")?;
    }
    Ok(())
}

/// What an extraction runs: the application's project directory, its build, the main class and every property the
/// application starts with, resolved from [`Options`] for the revision a run examines.
#[derive(Clone, Debug)]
pub struct Application {
    /// The application's project directory.
    pub project: PathBuf,
    /// The project's build: the options', or detected.
    pub build: Build,
    /// The main class, or none to find the one `@SpringBootApplication` class with a main method.
    pub main_class: Option<String>,
    /// Every property the application starts with ([`Options::effective_properties`]).
    pub properties: BTreeMap<String, String>,
}

impl Application {
    /// The application `options` select in the revision `cx` examines, checked as their inputs are, or none when the
    /// revision doesn't have its project (before it was added).
    pub fn read(cx: &Context, options: &Options) -> Result<Option<Application>> {
        text(&json!(options.project), "inputs.project")?;
        if let Some(main_class) = &options.main_class {
            text(&json!(main_class), "inputs.mainClass")?;
        }
        check_properties(&options.properties, options.profiles.as_deref())?;
        if !cx.subject_exists(&options.project)? {
            return Ok(None);
        }
        let project = path(cx.root(), &options.project, false, false)?;
        ensure!(project.is_dir(), "inputs.project must be the application's project directory");
        let build = match options.build {
            Some(build) => build,
            None => detect(&project).context(
                "No Gradle or Maven build was found in the project directory. Set inputs.project to the Spring Boot application's project, or inputs.build",
            )?,
        };
        Ok(Some(Application {
            project,
            build,
            main_class: options.main_class.clone(),
            properties: options.effective_properties(),
        }))
    }

    /// That the application is what [`Application::read`] resolves: its project a directory, its main class and
    /// properties what `inputs.mainClass` and `inputs.properties` must be.
    pub fn check(&self) -> Result<()> {
        ensure!(self.project.is_dir(), "inputs.project must be the application's project directory");
        if let Some(main_class) = &self.main_class {
            text(&json!(main_class), "inputs.mainClass")?;
        }
        check_properties(&self.properties, None)
    }
}
