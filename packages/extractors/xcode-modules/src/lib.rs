//! Xcode projects' modules: each target of every `.xcodeproj` with its
//! `PRODUCT_MODULE_NAME`, the targets it depends on and links, the Swift
//! package products it uses with the versions `Package.resolved` pins, and the
//! modules its Swift sources import. Everything is read from the project
//! files and sources; nothing runs.

mod graph;
mod locals;
mod packages;
mod pins;
mod plist;
mod project;
mod settings;
mod sources;
mod targets;

use anyhow::{Context as _, Result, ensure};
use project::Project;
use projections_extractor_sdk::{Context, Descriptor, Trust, extraction, input, strings};
use serde_json::{Value, json};

pub const ID: &str = "xcode-modules";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Xcode modules",
        description: "Xcode targets with their module names, target and package product dependencies, and the modules their Swift sources import",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "projects": "Array of .xcodeproj paths; default every one in the repository",
            "configuration": "Build configuration whose settings name modules; default each target's default configuration",
            "imports": "Read the modules each target's Swift files import; default true"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/*.xcodeproj/project.pbxproj"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named(inputs, &["projects"]);
    if hints.is_empty() {
        hints = under(".", &["**/*.xcodeproj/project.pbxproj"]);
    }
    hints.extend(under(".", &["**/Package.resolved"]));
    if inputs["imports"] != false {
        hints.extend(under(".", &["**/*.swift"]));
    }
    hints
}

pub fn collect(cx: &Context) -> Result<Value> {
    let definition = cx.definition();
    let inputs = &definition["inputs"];
    let imports = match inputs.get("imports") {
        None => true,
        Some(value) => value.as_bool().context("`inputs.imports` must be a boolean")?,
    };
    let configuration = inputs
        .get("configuration")
        .map(|_| input(definition, "configuration", None))
        .transpose()?;
    let mut projects = Vec::new();
    for path in paths(cx, inputs)? {
        let file = join(&path, "project.pbxproj");
        projects.push(Project::read(&path, &cx.read_source(&file)?)?);
    }
    let found = targets::targets(cx, &projects, &targets::Options { configuration, imports })?;
    let mut per_project = Vec::new();
    let mut described = Vec::new();
    for project in &projects {
        let resolved = pins::pins(cx, project, cx.files()?)?;
        described.push(
            json!({"path": project.path, "objectVersion": project.object_version, "resolved": resolved.as_ref().map(|(path, _)| path)}),
        );
        per_project.push((project.path.clone(), resolved.map(|(_, pins)| pins).unwrap_or_default()));
    }
    let (pins, conflicts) = pins::merge(per_project);
    let paths: Vec<String> = projects.iter().map(|project| project.path.clone()).collect();
    let mut graph = graph::build(&found, &pins, &paths, imports);
    // A package pinned differently by different projects shows each project's pin.
    for entity in &mut graph.entities {
        let identity = entity["label"].as_str().unwrap_or_default().to_owned();
        if entity["kind"] == "external-package"
            && let Some(by_project) = conflicts.get(&identity)
            && let Some(data) = entity["data"].as_object_mut()
        {
            for field in ["version", "revision", "branch"] {
                data.remove(field);
            }
            data.insert("resolved".into(), json!(by_project));
        }
    }
    let unnamed: Vec<&str> = found
        .iter()
        .filter(|target| target.module.is_none())
        .map(|target| target.id.as_str())
        .collect();
    let unread: Vec<&Value> = found.iter().flat_map(|target| &target.unread).collect();
    let missing: std::collections::BTreeSet<&String> = found.iter().flat_map(|target| &target.missing).collect();
    let mut metadata = json!({
        "projects": described, "unresolvedModules": unnamed, "unresolved": graph.unresolved, "unreadSources": unread,
        "missingSources": missing,
    });
    let mut limitations = Vec::new();
    if imports {
        limitations.push(
            "Imports are read from the Swift sources' text: imports inside `#if` count whichever branch they're in (marked `conditional`), and `canImport` isn't evaluated.".to_owned(),
        );
        if !missing.is_empty() {
            limitations.push(format!(
                "{} Swift source{} the projects list {} in the revision (generated at build time, or ignored by Git), so {} imports aren't read; `missingSources` lists {}.",
                missing.len(),
                if missing.len() == 1 { "" } else { "s" },
                if missing.len() == 1 { "isn't" } else { "aren't" },
                if missing.len() == 1 { "its" } else { "their" },
                if missing.len() == 1 { "it" } else { "them" },
            ));
        }
    }
    for project in &projects {
        if packages::local_references(project).any(|path| packages::local_folder(cx, project, path).is_none()) {
            limitations.push(format!(
                "{} has local Swift package references outside the repository that were not read.",
                project.path
            ));
        }
    }
    if !limitations.is_empty() {
        metadata["limitations"] = json!(limitations);
    }
    Ok(extraction("graph/v0", graph.entities, graph.relationships, Some(metadata)))
}

/// The `.xcodeproj` directories to read: those `inputs.projects` names that the
/// revision has, else every one in it.
fn paths(cx: &Context, inputs: &Value) -> Result<Vec<String>> {
    if let Some(declared) = inputs.get("projects") {
        let mut found = Vec::new();
        let declared = strings(declared, "inputs.projects")?;
        ensure!(
            !declared.is_empty(),
            "`inputs.projects` must name at least one .xcodeproj directory"
        );
        for path in declared {
            let path = path.trim_end_matches('/').to_owned();
            ensure!(
                path.ends_with(".xcodeproj"),
                "`inputs.projects` names .xcodeproj directories, not {path}"
            );
            if cx.subject_exists(&join(&path, "project.pbxproj"))? {
                found.push(path);
            }
        }
        return Ok(found);
    }
    let files = cx.files()?;
    // A revision without any (before the app was added) has no modules.
    cx.subject_matches("**/*.xcodeproj/project.pbxproj", files)?;
    Ok(files
        .iter()
        .filter_map(|file| file.strip_suffix("/project.pbxproj"))
        .filter(|dir| dir.ends_with(".xcodeproj"))
        .map(str::to_owned)
        .collect())
}

/// `name` in the directory `dir` (empty for the project's root).
pub(crate) fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The directory holding `path`: empty for a file at the root.
pub(crate) fn parent_dir(path: &str) -> String {
    path.rsplit_once('/').map(|(dir, _)| dir.to_owned()).unwrap_or_default()
}

pub(crate) fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
