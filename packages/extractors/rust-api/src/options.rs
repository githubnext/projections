//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the rustdoc stage is
//! made with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stage and [`crate::rustdoc`] make too, so a value given by hand is checked as its input is.

use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Diagnostic, fail, input, strings, text};
use serde_json::{Value, json};

/// The manifest a definition without `inputs.manifestPath` documents.
pub const DEFAULT_MANIFEST: &str = "Cargo.toml";
/// The Cargo a definition without `inputs.cargoPath` runs.
pub const DEFAULT_CARGO: &str = "cargo";

/// The built-in's inputs, which the rustdoc stage takes ([`crate::rustdoc_stage`]): a pre-generated rustdoc JSON file
/// to import, or how `cargo rustdoc` documents the crate. The default documents `Cargo.toml`'s package.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.rustdocJson`: the rustdoc JSON file imported in place of running `cargo rustdoc`; the others aren't read
    /// with it.
    pub rustdoc_json: Option<String>,
    /// How `cargo rustdoc` documents the crate.
    pub build: Build,
}

/// How `cargo rustdoc` documents the crate ([`crate::rustdoc`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// `inputs.manifestPath`: the manifest of the package (or workspace) documented.
    pub manifest_path: String,
    /// `inputs.package`: the package documented in a workspace; a revision without it is absent.
    pub package: Option<String>,
    /// `inputs.features`, `inputs.allFeatures` and `inputs.noDefaultFeatures`.
    pub features: Vec<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    /// `inputs.toolchain`: the installed rustup toolchain that documents it, such as a pinned nightly.
    pub toolchain: Option<String>,
    /// `inputs.rustflags` and `inputs.rustdocflags`: the flags for every crate built, and for rustdoc, in place of the
    /// environment's and `build.rustflags`.
    pub rustflags: Option<Vec<String>>,
    pub rustdocflags: Option<Vec<String>>,
    /// `inputs.cargoPath`: the Cargo that runs.
    pub cargo_path: String,
}

impl Default for Build {
    fn default() -> Self {
        Build {
            manifest_path: DEFAULT_MANIFEST.to_owned(),
            package: None,
            features: Vec::new(),
            all_features: false,
            no_default_features: false,
            toolchain: None,
            rustflags: None,
            rustdocflags: None,
            cargo_path: DEFAULT_CARGO.to_owned(),
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.rustdocJson`
/// alone when it's given, else `inputs.manifestPath`, `inputs.package`, `inputs.features`, `inputs.allFeatures`,
/// `inputs.noDefaultFeatures`, `inputs.toolchain`, `inputs.rustflags`, `inputs.rustdocflags`, then `inputs.cargoPath`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if inputs.get("rustdocJson").is_some() {
        return Ok(Options {
            rustdoc_json: Some(
                input(definition, "rustdocJson", None)
                    .map_err(|error| invalid("rustdocJson", &error))?
                    .to_owned(),
            ),
            build: Build::default(),
        });
    }
    let manifest_path = input(definition, "manifestPath", Some(DEFAULT_MANIFEST))
        .map_err(|error| invalid("manifestPath", &error))?
        .to_owned();
    let named = |name: &str| -> Result<Option<String>> {
        inputs
            .get(name)
            .map(|_| Ok(input(definition, name, None).map_err(|error| invalid(name, &error))?.to_owned()))
            .transpose()
    };
    let package = named("package")?;
    let features = inputs
        .get("features")
        .map(|value| strings(value, "inputs.features"))
        .transpose()
        .map_err(|error| invalid("features", &error))?
        .unwrap_or_default();
    let switch = |name: &str| -> Result<bool> {
        match inputs.get(name) {
            None => Ok(false),
            Some(value) => {
                if !value.is_boolean() {
                    return Err(invalid(name, &anyhow!("`inputs.{name}` must be a boolean")));
                }
                Ok(value == true)
            }
        }
    };
    let all_features = switch("allFeatures")?;
    let no_default_features = switch("noDefaultFeatures")?;
    let toolchain = named("toolchain")?;
    if let Some(toolchain) = &toolchain {
        check_toolchain(toolchain)?;
    }
    let flags = |name: &str| {
        inputs
            .get(name)
            .map(|value| strings(value, &format!("inputs.{name}")))
            .transpose()
            .map_err(|error| invalid(name, &error))
    };
    let rustflags = flags("rustflags")?;
    let rustdocflags = flags("rustdocflags")?;
    let cargo_path = input(definition, "cargoPath", Some(DEFAULT_CARGO))
        .map_err(|error| invalid("cargoPath", &error))?
        .to_owned();
    Ok(Options {
        rustdoc_json: None,
        build: Build {
            manifest_path,
            package,
            features,
            all_features,
            no_default_features,
            toolchain,
            rustflags,
            rustdocflags,
            cargo_path,
        },
    })
}

/// That `toolchain` is what `inputs.toolchain` must be: a rustup toolchain's name.
fn check_toolchain(toolchain: &str) -> Result<()> {
    if toolchain.starts_with('-') || toolchain.contains(['/', '\\']) {
        return Err(invalid("toolchain", &anyhow!("`inputs.toolchain` must name a rustup toolchain")));
    }
    Ok(())
}

/// That `build` is what its inputs must be, each checked as `options` checks it.
pub(crate) fn check_build(build: &Build) -> Result<()> {
    let check = |value: &str, name: &str| -> Result<()> {
        text(&json!(value), &format!("inputs.{name}")).map_err(|error| invalid(name, &error))?;
        Ok(())
    };
    check(&build.manifest_path, "manifestPath")?;
    if let Some(package) = &build.package {
        check(package, "package")?;
    }
    for feature in &build.features {
        check(feature, "features")?;
    }
    if let Some(toolchain) = &build.toolchain {
        check(toolchain, "toolchain")?;
        check_toolchain(toolchain)?;
    }
    for (name, flags) in [("rustflags", &build.rustflags), ("rustdocflags", &build.rustdocflags)] {
        for flag in flags.iter().flatten() {
            check(flag, name)?;
        }
    }
    check(&build.cargo_path, "cargoPath")?;
    Ok(())
}

/// That `rustdoc_json` is what `inputs.rustdocJson` must be: a nonempty string without NULs.
pub(crate) fn check_rustdoc_json(rustdoc_json: &str) -> Result<()> {
    text(&json!(rustdoc_json), "inputs.rustdocJson").map_err(|error| invalid("rustdocJson", &error))?;
    Ok(())
}

/// The failure of `inputs.{name}`, one of the built-in's inputs, that isn't what it must be, for `error`.
pub(crate) fn invalid(name: &str, error: &anyhow::Error) -> anyhow::Error {
    let (what, instead) = match name {
        "rustdocJson" => (
            "a file in the repository",
            "set it to the rustdoc JSON file's path, relative to the project",
        ),
        "manifestPath" => (
            "a file in the repository",
            "set it to the crate's Cargo.toml, relative to the project",
        ),
        "package" => ("a package name", "set it to the name of the workspace package to document"),
        "features" => ("a list of feature names", "set it to the features to enable, such as serde"),
        "allFeatures" | "noDefaultFeatures" => ("true or false", "set it to a boolean"),
        "toolchain" => (
            "a rustup toolchain",
            "set it to an installed one's name, such as nightly-2026-09-17",
        ),
        "rustflags" | "rustdocflags" => ("a list of flags", "set it to a list of strings, one per flag"),
        "cargoPath" => ("a program", "set it to the Cargo executable's name or path"),
        _ => ("what this extractor reads", "fix it"),
    };
    fail(
        format!("inputs.{name} isn't {what}: {instead}"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}
