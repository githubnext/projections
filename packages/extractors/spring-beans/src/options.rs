//! The definition's inputs: which project to build, with which build, which beans to keep and the properties the
//! application starts with.

use crate::constants::WITHOUT_SERVICES;
use crate::failure::failing;
use crate::toolchain::{Build, detect};
use anyhow::{Context as _, Result, anyhow, ensure};
use projections_extractor_sdk::{Context, Diagnostic, fail, input, object, path, strings};
use serde_json::Value;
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

/// What an extraction runs, read from the definition's inputs.
#[derive(Clone, Debug)]
pub struct Options {
    /// The application's project directory (`inputs.project`).
    pub project: PathBuf,
    /// The project's build (`inputs.build`, or detected).
    pub build: Build,
    /// Which beans the extraction keeps (`inputs.include`).
    pub include: Include,
    /// The main class (`inputs.mainClass`), or none to find the one `@SpringBootApplication` class with a main method.
    pub main_class: Option<String>,
    /// Every property the application starts with: [`WITHOUT_SERVICES`], then `inputs.properties` and
    /// `inputs.profiles` (as `spring.profiles.active`) over them.
    pub properties: BTreeMap<String, String>,
}

impl Default for Options {
    /// The options of a definition without inputs, for a project at the root built with Gradle.
    fn default() -> Self {
        Options {
            project: PathBuf::from("."),
            build: Build::Gradle,
            include: Include::Application,
            main_class: None,
            properties: without_services(),
        }
    }
}

/// [`WITHOUT_SERVICES`], by name.
pub fn without_services() -> BTreeMap<String, String> {
    WITHOUT_SERVICES
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

impl Options {
    /// The options `cx`'s definition sets, or none when the revision doesn't have its project (before it was added).
    pub fn read(cx: &Context) -> Result<Option<Options>> {
        let (root, d) = (cx.root(), cx.definition());
        let relative = input(d, "project", Some(".")).map_err(|error| failing(PROJECT, None, error))?;
        if !cx.subject_exists(relative)? {
            return Ok(None);
        }
        let project = path(root, relative, false, false).map_err(|error| failing(PROJECT, None, error))?;
        if !project.is_dir() {
            return Err(fail(PROJECT, Some(Diagnostic::new("Not a directory").at(relative, None))));
        }
        let build = match d["inputs"].get("build") {
            None => detect(&project).ok_or_else(|| {
                fail(
                    "No Gradle or Maven build was found in the project directory: set inputs.project to the Spring Boot application's project, or set inputs.build",
                    Some(Diagnostic::new(
                        "The project directory has no build.gradle, build.gradle.kts, settings.gradle, settings.gradle.kts or pom.xml",
                    )),
                )
            })?,
            Some(_) => match input(d, "build", None) {
                Ok("gradle") => Build::Gradle,
                Ok("maven") => Build::Maven,
                Ok(other) => return Err(failing(BUILD, None, anyhow!("inputs.build must be gradle or maven, not {other}"))),
                Err(error) => return Err(failing(BUILD, None, error)),
            },
        };
        let include = match input(d, "include", Some("application")) {
            Ok("application") => Include::Application,
            Ok("all") => Include::All,
            Ok(_) => return Err(failing(INCLUDE, None, anyhow!("inputs.include must be application or all"))),
            Err(error) => return Err(failing(INCLUDE, None, error)),
        };
        let properties = properties(d)?;
        let main_class = match d["inputs"].get("mainClass") {
            None => None,
            Some(_) => Some(
                input(d, "mainClass", None)
                    .map_err(|error| {
                        failing(
                            "inputs.mainClass isn't a class name: set it to the application's main class, or leave it out to find it",
                            None,
                            error,
                        )
                    })?
                    .to_owned(),
            ),
        };
        Ok(Some(Options {
            project,
            build,
            include,
            main_class,
            properties,
        }))
    }

    /// Each of [`WITHOUT_SERVICES`] that `inputs.properties` overrode, as `name=value`, in their order.
    pub fn overridden(&self) -> Vec<String> {
        WITHOUT_SERVICES
            .iter()
            .filter_map(|(name, default)| {
                let effective = self.properties.get(*name)?;
                (effective != default).then(|| format!("{name}={effective}"))
            })
            .collect()
    }
}

/// The summary of an `inputs.project` that isn't the application's project directory.
const PROJECT: &str = "inputs.project isn't a directory in the repository: set it to the Spring Boot application's project directory";

/// The summary of an `inputs.build` that isn't a build.
const BUILD: &str = "inputs.build isn't a build spring-di runs: set it to gradle or maven";

/// The summary of an `inputs.include` that isn't a selection of beans.
const INCLUDE: &str = "inputs.include isn't a selection of beans: set it to application or all";

/// `inputs.properties` and `inputs.profiles` over [`WITHOUT_SERVICES`], failing as the built-in does on an invalid one.
fn properties(d: &Value) -> Result<BTreeMap<String, String>> {
    let mut properties = without_services();
    if let Some(value) = d["inputs"].get("properties") {
        read_properties(value, &mut properties).map_err(|error| {
            failing(
                "inputs.properties isn't a map of property names to single-line values: fix the entry the first error names",
                None,
                error,
            )
        })?;
    }
    if let Some(value) = d["inputs"].get("profiles") {
        let profiles = strings(value, "inputs.profiles").map_err(|error| {
            failing(
                "inputs.profiles isn't a list of profiles: set it to the names of the Spring profiles to activate",
                None,
                error,
            )
        })?;
        properties.insert("spring.profiles.active".into(), profiles.join(","));
    }
    Ok(properties)
}

/// Each of `inputs.properties` (`value`) into `properties`.
fn read_properties(value: &Value, properties: &mut BTreeMap<String, String>) -> Result<()> {
    for (name, value) in object(value, "inputs.properties")? {
        let value = value
            .as_str()
            .with_context(|| format!("inputs.properties.{name} must be a string"))?;
        ensure!(
            !name.is_empty() && !name.contains(['=', '\n']) && !value.contains('\n'),
            "inputs.properties must map property names to single-line values"
        );
        properties.insert(name.clone(), value.to_owned());
    }
    Ok(())
}
