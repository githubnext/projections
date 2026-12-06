//! The Aspire app model: the resources an AppHost declares and how they
//! depend on each other, read from its C# source without the .NET SDK.
//!
//! An AppHost is a project (or file-based app) whose source calls
//! `DistributedApplication.CreateBuilder`. Each `builder.Add*("name")` is a
//! resource (a project, container, executable, database, cache, broker,
//! parameter …), each `.WithReference(x)` and `.WaitFor(x)` a relationship,
//! and each AppHost a boundary around its resources. See `model.rs` for how
//! far the source is evaluated.

mod graph;
mod kinds;
mod lexer;
mod model;
mod parse;

use anyhow::Result;
use model::AppHost;
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Trust, basename, globs, parent};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const ID: &str = "aspire-app-model";

/// Build output, never source.
const DEFAULT_EXCLUDES: [&str; 2] = ["**/bin/**", "**/obj/**"];

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Aspire app model",
        description: "The resources an Aspire AppHost declares (projects, containers, executables, databases, caches, brokers and parameters) with their references and waits, read from its C# source",
        schema: "architecture/v0",
        renderer: "architecture",
        trust: Trust::None,
        access: Access::Files,
        determinism: Determinism::Pure,
        inputs: json!({
            "include": "Array of globs selecting the C# files to read; default every .cs file. A file that calls DistributedApplication.CreateBuilder is an AppHost",
            "exclude": "Array of globs to skip, in addition to bin and obj directories"
        }),
        template_inputs: None,
        template_execution: None,
        // Explore proposes it only for a file that calls DistributedApplication.CreateBuilder.
        detects: &["**/AppHost.cs", "**/apphost.cs", "**/Program.cs"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// Whether C# source declares an AppHost: it calls `DistributedApplication.CreateBuilder`.
pub fn declares_app_host(source: &str) -> bool {
    model::declares_app_host(source)
}

pub fn collect(cx: &Context) -> Result<Value> {
    let inputs = &cx.definition()["inputs"];
    let include = globs(inputs.get("include").filter(|value| !value.is_null()), "inputs.include")?;
    let mut exclude = globs(inputs.get("exclude").filter(|value| !value.is_null()), "inputs.exclude")?;
    exclude.extend(globs(Some(&json!(DEFAULT_EXCLUDES)), "default excludes")?);
    let files = cx.files()?;
    let sources: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|file| file.ends_with(".cs"))
        .filter(|file| include.is_empty() || include.iter().any(|glob| glob.is_match(file)))
        .filter(|file| !exclude.iter().any(|glob| glob.is_match(file)))
        .collect();
    let mut apps: BTreeMap<String, (AppHost, Vec<(String, String)>)> = BTreeMap::new();
    for file in sources {
        let source = cx.read_source(file)?;
        if !declares_app_host(&source) {
            continue;
        }
        let directory = parent(file).to_owned();
        let (app, read) = match apps.get_mut(&directory) {
            Some(entry) => entry,
            None => {
                let app = app_host(cx, files, &directory)?;
                apps.entry(directory.clone()).or_insert((app, Vec::new()))
            }
        };
        app.files.push(file.to_owned());
        project_directives(app, &source);
        read.push((file.to_owned(), source));
    }
    let mut hosts = Vec::new();
    for (_, (mut app, read)) in apps {
        for (file, source) in &read {
            model::evaluate(&mut app, file, source);
        }
        hosts.push(app);
    }
    let unresolved: usize = hosts.iter().map(|app| app.unresolved.len()).sum();
    if unresolved > 0 {
        cx.diagnose(&format!(
            "{unresolved} AppHost calls couldn't be resolved statically; they are listed in metadata.unresolved"
        ));
    }
    let mut extraction = graph::graph(&hosts);
    if hosts.is_empty() {
        cx.missing_input("**/*.cs");
        extraction["presence"] = json!("absent");
    } else {
        extraction["presence"] = json!("present");
    }
    Ok(extraction)
}

/// An AppHost in `directory`: its project file, if it has one, and the projects that file references.
fn app_host(cx: &Context, files: &[String], directory: &str) -> Result<AppHost> {
    let project = files
        .iter()
        .find(|file| file.ends_with(".csproj") && parent(file) == directory)
        .cloned();
    let label = match &project {
        Some(project) => basename(project).trim_end_matches(".csproj").to_owned(),
        None if directory == "." => "AppHost".to_owned(),
        None => basename(directory).to_owned(),
    };
    let mut app = AppHost {
        directory: directory.to_owned(),
        label,
        project: project.clone(),
        ..AppHost::default()
    };
    if let Some(project) = project {
        for reference in project_references(&cx.read_source(&project)?) {
            add_project(&mut app, &reference);
        }
    }
    Ok(app)
}

/// The `Include` of each `<ProjectReference>` an AppHost's project file makes a project resource type of.
pub(crate) fn project_references(project: &str) -> Vec<String> {
    let mut references = Vec::new();
    for element in project.split("<ProjectReference").skip(1) {
        let Some(end) = element.find('>') else { continue };
        let attributes = &element[..end];
        if attributes.contains("IsAspireProjectResource=\"false\"") {
            continue;
        }
        if let Some(start) = attributes.find("Include=\"") {
            let rest = &attributes[start + "Include=\"".len()..];
            if let Some(stop) = rest.find('"') {
                references.push(rest[..stop].to_owned());
            }
        }
    }
    references
}

/// The `#:project` directives of a file-based AppHost.
fn project_directives(app: &mut AppHost, source: &str) {
    for line in source.lines() {
        if let Some(path) = line.trim().strip_prefix("#:project") {
            add_project(app, path.trim());
        }
    }
}

/// Records the `Projects.*` class Aspire generates for a referenced project: its file name with `_` for each
/// character a C# identifier can't hold.
fn add_project(app: &mut AppHost, reference: &str) {
    let path = model::join(&app.directory, reference);
    let file = basename(&path);
    let stem = file.strip_suffix(".csproj").unwrap_or(file);
    let mut class: String = stem
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if class.starts_with(|character: char| character.is_ascii_digit()) {
        class.insert(0, '_');
    }
    app.projects.insert(class, path);
}

#[cfg(test)]
mod tests;
