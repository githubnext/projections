//! The packages a Mix project locks: `mix.lock` with the dependencies each
//! `mix.exs` declares (an umbrella's applications too), read from the
//! revision's files with no Elixir, no Mix and no network.

mod entities;
mod graph;
mod mix;
mod term;

use anyhow::{Context as _, Result};
use mix::{Dependency, Manifest};
use projections_extractor_sdk::{Context, Descriptor, Trust, extraction, input, key, repository_path};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ID: &str = "mix-dependencies";

pub(crate) const ROOT: &str = "project-root";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Mix dependencies",
        description: "The Hex and Git packages a mix.lock locks, what each depends on and which each mix.exs declares",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({"root": "Repository-relative project or umbrella directory holding mix.exs and mix.lock; default \".\""}),
        template_inputs: None,
        template_execution: None,
        detects: &["mix.lock", "**/mix.lock"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    under_input(inputs, "root", &["**/mix.exs", "mix.lock"])
}

/// A Mix project: the root, or an umbrella application.
pub(crate) struct Project {
    pub id: String,
    pub label: String,
    /// Its directory relative to the root (`.` for the root).
    pub directory: String,
    pub manifest: Option<String>,
    pub version: Option<String>,
    /// `None` when its `deps` are built by code that reading can't follow.
    pub dependencies: Option<Vec<Dependency>>,
}

pub fn collect(cx: &Context) -> Result<Value> {
    let root = repository_path(input(cx.definition(), "root", Some("."))?)?;
    let join = |name: &str| {
        if root.is_empty() {
            name.to_owned()
        } else {
            format!("{root}/{name}")
        }
    };
    let (manifest_path, lock_path) = (join("mix.exs"), join("mix.lock"));
    let files: BTreeSet<&str> = cx.files()?.iter().map(String::as_str).collect();
    // The subject is the project: its mix.exs, else its mix.lock. A revision with neither (before the project was
    // added) has no packages, and a lockfile's absence beside the manifest isn't a missing subject.
    let anchor = if files.contains(manifest_path.as_str()) || !files.contains(lock_path.as_str()) {
        &manifest_path
    } else {
        &lock_path
    };
    if !cx.subject_exists(anchor)? {
        return Ok(extraction("graph/v0", vec![], vec![], None));
    }
    let read_manifest = |path: &str| -> Result<Option<Manifest>> {
        Ok(if files.contains(path) {
            Some(mix::manifest(&cx.read_source(path)?))
        } else {
            None
        })
    };
    let manifest = read_manifest(&manifest_path)?;
    let locked = if cx.input_exists(&lock_path)? {
        Some(mix::lockfile(&cx.read_source(&lock_path)?).with_context(|| format!("Cannot read {lock_path}"))?)
    } else {
        None
    };
    let directory = if root.is_empty() { "." } else { root.as_str() };
    let mut projects = vec![Project {
        id: ROOT.to_owned(),
        label: manifest.as_ref().and_then(|m| m.app.clone()).unwrap_or_else(|| {
            directory
                .rsplit('/')
                .next()
                .filter(|name| *name != ".")
                .unwrap_or("(project root)")
                .to_owned()
        }),
        directory: ".".to_owned(),
        manifest: manifest.as_ref().map(|_| manifest_path.clone()),
        version: manifest.as_ref().and_then(|m| m.version.clone()),
        dependencies: manifest.as_ref().map_or(Some(vec![]), |m| m.dependencies.clone()),
    }];
    // An umbrella's applications, each `<apps_path>/<name>/mix.exs`.
    if let Some(apps) = manifest.as_ref().and_then(|m| m.apps_path.as_deref()) {
        let prefix = join(apps.trim_end_matches('/'));
        let mut applications: Vec<&str> = files
            .iter()
            .filter_map(|file| file.strip_prefix(&format!("{prefix}/"))?.strip_suffix("/mix.exs"))
            .filter(|name| !name.contains('/'))
            .collect();
        applications.sort();
        for name in applications {
            let path = format!("{prefix}/{name}/mix.exs");
            let app = read_manifest(&path)?.unwrap_or_default();
            let label = app.app.clone().unwrap_or_else(|| name.to_owned());
            projects.push(Project {
                id: key(&["project", &label]),
                label,
                directory: format!("{}/{name}", apps.trim_end_matches('/')),
                manifest: Some(path),
                version: app.version,
                dependencies: app.dependencies,
            });
        }
    }
    Ok(graph::build(projects, locked.as_deref(), &lock_path))
}
