//! Running Cargo: `cargo rustdoc` for the documented crate, then `cargo
//! metadata` and `cargo rustdoc` again for each crate its glob re-exports read from.

use crate::{MAX_RUSTDOC_BYTES, model};
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, execute, parse_json, read_file};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// The most other crates documented to expand glob re-exports of them, which
/// can chain from crate to crate.
const MAX_DEPENDENCIES: usize = 8;

/// How each `cargo` command of an extraction runs: the same Cargo, manifest,
/// toolchain, feature selection and target directory.
pub(crate) struct Cargo<'a> {
    pub(crate) cx: &'a Context,
    pub(crate) root: &'a Path,
    pub(crate) program: String,
    pub(crate) manifest: String,
    pub(crate) package: Option<String>,
    pub(crate) features: Vec<String>,
    pub(crate) switches: Vec<String>,
    pub(crate) target: PathBuf,
    pub(crate) overrides: BTreeMap<String, String>,
}

impl Cargo<'_> {
    fn run(&self, argv: Vec<String>) -> Result<String> {
        execute(self.cx, self.root, argv, None, self.overrides.clone(), true)
    }

    /// `cargo rustdoc` for `package`'s library, with `selection`'s feature flags.
    pub(crate) fn rustdoc(&self, package: Option<&str>, selection: Vec<String>) -> Result<String> {
        let mut argv = vec![
            self.program.clone(),
            "rustdoc".into(),
            "--lib".into(),
            "--manifest-path".into(),
            self.manifest.clone(),
            "--target-dir".into(),
            self.target.to_string_lossy().into_owned(),
        ];
        if let Some(package) = package {
            argv.extend(["--package".into(), package.to_owned()]);
        }
        argv.extend(selection);
        argv.extend([
            "--".into(),
            "-Z".into(),
            "unstable-options".into(),
            "--output-format".into(),
            "json".into(),
        ]);
        self.run(argv)
    }

    /// The documented package's feature flags; `qualified` names its features
    /// `package/feature`, as a command that selects no package needs them.
    pub(crate) fn selection(&self, qualified: bool) -> Vec<String> {
        let mut flags = self.switches.clone();
        if !self.features.is_empty() {
            let features: Vec<String> = match (&self.package, qualified) {
                (Some(package), true) => self
                    .features
                    .iter()
                    .map(|feature| {
                        if feature.contains('/') {
                            feature.clone()
                        } else {
                            format!("{package}/{feature}")
                        }
                    })
                    .collect(),
                _ => self.features.clone(),
            };
            flags.extend(["--features".into(), features.join(",")]);
        }
        flags
    }
}

pub(crate) fn read_rustdoc(document: &Path) -> Result<Value> {
    let bytes = read_file(document, MAX_RUSTDOC_BYTES)?;
    let text = String::from_utf8(bytes).context("rustdoc JSON is not UTF-8")?;
    parse_json(&text).context("rustdoc wrote invalid JSON")
}

/// The rustdoc JSON of each crate the document's glob re-exports read from,
/// and of the crates theirs do, found with `cargo metadata`; the crates that
/// can't be documented are limitations.
pub(crate) fn dependencies(cargo: &Cargo, document: &Value) -> Result<(Vec<Value>, BTreeSet<String>)> {
    let (mut documents, mut limitations) = (Vec::new(), BTreeSet::new());
    let globbed = model::glob_crates(document);
    if globbed.is_empty() {
        return Ok((documents, limitations));
    }
    let mut argv = vec![
        cargo.program.clone(),
        "metadata".into(),
        "--format-version".into(),
        "1".into(),
        "--manifest-path".into(),
        cargo.manifest.clone(),
    ];
    argv.extend(cargo.selection(true));
    let Some(metadata) = cargo.run(argv).ok().and_then(|stdout| parse_json(&stdout).ok()) else {
        for name in globbed {
            limitations.insert(format!("crate `{name}` was not documented: `cargo metadata` failed"));
        }
        return Ok((documents, limitations));
    };
    let packages = metadata["packages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let members: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let root = match &cargo.package {
        Some(name) => packages
            .iter()
            .find(|package| package["name"] == name.as_str() && package["id"].as_str().is_some_and(|id| members.contains(id)))
            .and_then(|package| package["id"].as_str()),
        None => metadata["resolve"]["root"].as_str(),
    };
    let mut queue: VecDeque<(Option<&str>, String)> = globbed.into_iter().map(|name| (root, name)).collect();
    let mut seen = BTreeSet::new();
    while let Some((from, name)) = queue.pop_front() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(package) = from.and_then(|from| dependency(&metadata, packages, from, &name)) else {
            limitations.insert(format!("crate `{name}` was not documented: it is not a Cargo dependency"));
            continue;
        };
        if documents.len() == MAX_DEPENDENCIES {
            limitations.insert(format!(
                "crate `{name}` was not documented: at most {MAX_DEPENDENCIES} crates are documented to expand glob re-exports"
            ));
            continue;
        }
        let (id, spec) = (
            package["id"].as_str().unwrap_or_default(),
            format!(
                "{}@{}",
                package["name"].as_str().unwrap_or_default(),
                package["version"].as_str().unwrap_or_default()
            ),
        );
        // A workspace member documented alone has only its own default features; anything else
        // has the ones the workspace's build unifies, and Cargo refuses features for it.
        let selection = if members.contains(id) {
            let features: Vec<&str> = metadata["resolve"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|node| node["id"] == id)
                .and_then(|node| node["features"].as_array())
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mut selection = vec!["--no-default-features".to_owned()];
            if !features.is_empty() {
                selection.extend(["--features".to_owned(), features.join(",")]);
            }
            selection
        } else {
            Vec::new()
        };
        let file = cargo.target.join("doc").join(format!("{name}.json"));
        match cargo.rustdoc(Some(&spec), selection).and_then(|_| read_rustdoc(&file)) {
            Ok(dependency) => {
                queue.extend(model::glob_crates(&dependency).into_iter().map(|next| (Some(id), next)));
                documents.push(dependency);
            }
            Err(_) => {
                limitations.insert(format!("crate `{name}` was not documented: `cargo rustdoc` failed for `{spec}`"));
            }
        }
    }
    Ok((documents, limitations))
}

/// The package that is crate `name` among package `from`'s dependencies.
fn dependency<'m>(metadata: &Value, packages: &'m [Value], from: &str, name: &str) -> Option<&'m Value> {
    let node = metadata["resolve"]["nodes"].as_array()?.iter().find(|node| node["id"] == from)?;
    node["deps"]
        .as_array()?
        .iter()
        .filter_map(|dependency| dependency["pkg"].as_str())
        .filter_map(|id| packages.iter().find(|package| package["id"] == id))
        .find(|package| library(package).as_deref() == Some(name))
}

/// A package's library crate name.
fn library(package: &Value) -> Option<String> {
    package["targets"]
        .as_array()?
        .iter()
        .find(|target| {
            target["kind"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|kind| ["lib", "rlib", "dylib", "proc-macro"].contains(&kind.as_str().unwrap_or_default()))
        })
        .and_then(|target| target["name"].as_str())
        .map(|name| name.replace('-', "_"))
}
