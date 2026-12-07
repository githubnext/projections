//! The Aspire app model: the resources an AppHost declares and how they
//! depend on each other, read from its C# source without the .NET SDK.
//!
//! An AppHost is a project (or file-based app) whose source calls
//! `DistributedApplication.CreateBuilder`. Each `builder.Add*("name")` is a
//! resource (a project, container, executable, database, cache, broker,
//! parameter …), each `.WithReference(x)` and `.WaitFor(x)` a relationship,
//! and each AppHost a boundary around its resources. See `model` for how
//! far the source is evaluated.

mod constants;
mod graph;
mod kinds;
mod lexer;
mod model;
mod msbuild;
mod parse;
mod scope;

use anyhow::{Context as _, Result};
use constants::Constants;
use model::AppHost;
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Trust, basename, globs, parent};
pub use scope::scope;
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
            "exclude": "Array of globs to skip, in addition to bin and obj directories",
            "includeTests": "Set true to read AppHosts in test projects too (a project that sets IsTestProject or references a test SDK or framework, or a tests directory); by default they are skipped"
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

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let include = globs(inputs, &["include"]);
    if !include.is_empty() {
        return include;
    }
    under(
        ".",
        &["**/*AppHost*/**", "**/AppHost.cs", "**/apphost.cs", "**/Program.cs", "**/*.csproj"],
    )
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
    let tests = match inputs.get("includeTests") {
        None | Some(Value::Null) => false,
        Some(value) => value.as_bool().context("inputs.includeTests must be a boolean")?,
    };
    let files = cx.files()?;
    let excluded = |file: &str| exclude.iter().any(|glob| glob.is_match(file));
    let sources: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|file| file.ends_with(".cs"))
        .filter(|file| include.is_empty() || include.iter().any(|glob| glob.is_match(file)))
        .filter(|file| !excluded(file))
        .filter(|file| tests || !msbuild::in_test_directory(file))
        .collect();
    let projects = project_files(files);
    let mut known_tests = BTreeMap::new();
    let mut apps: BTreeMap<String, (AppHost, Vec<(String, String)>)> = BTreeMap::new();
    for file in sources {
        let source = cx.read_source(file)?;
        if !declares_app_host(&source) {
            continue;
        }
        if !tests && msbuild::in_test_project(cx, &projects, file, &mut known_tests) {
            continue;
        }
        let directory = parent(file).to_owned();
        let (app, read) = match apps.get_mut(&directory) {
            Some(entry) => entry,
            None => {
                let app = app_host(cx, files, &projects, &directory)?;
                apps.entry(directory.clone()).or_insert((app, Vec::new()))
            }
        };
        app.files.push(file.to_owned());
        project_directives(app, &source);
        read.push((file.to_owned(), source));
    }
    let mut constant_sources: BTreeMap<&str, Option<String>> = BTreeMap::new();
    let mut hosts = Vec::new();
    for (_, (mut app, read)) in apps {
        // The const fields its names may be: its own project's (or a file-based AppHost's own files') and the projects'
        // it references, each only the files that project owns, not a project nested in its directory.
        let own = app.project.as_ref().map(|_| app.directory.as_str());
        let directories: Vec<&str> = own.into_iter().chain(app.references.iter().map(String::as_str)).collect();
        let read_here: Vec<&str> = files
            .iter()
            .map(String::as_str)
            .filter(|file| file.ends_with(".cs") && !excluded(file))
            .filter(|file| read.iter().any(|(read, _)| read == file) || directories.contains(&msbuild::project_directory(&projects, file)))
            .collect();
        for file in &read_here {
            constant_sources
                .entry(file)
                .or_insert_with(|| cx.read_source(file).ok().filter(|source| constants::may_declare(source)));
        }
        // The AppHost's own files are compiled with its project's symbols; another project's may define others.
        let own_symbols = app.symbols.clone();
        let own_directory = app.project.as_ref().map(|_| app.directory.clone());
        app.constants = Constants::read_with(
            read_here
                .iter()
                .filter_map(|file| Some((*file, constant_sources.get(file)?.as_deref()?))),
            |file| (own_directory.as_deref() == Some(msbuild::project_directory(&projects, file))).then_some(&own_symbols),
        );
        let helpers = helper_sources(cx, files, &projects, &app, &read, &excluded);
        for (file, source) in &read {
            model::evaluate_with(&mut app, file, source, &helpers);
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

/// The other C# files of an AppHost's project (none for a file-based AppHost, which is one file), whose helper methods
/// its calls are followed into: those that name a builder or resource builder type, as a helper's parameters do.
fn helper_sources(
    cx: &Context,
    files: &[String],
    projects: &BTreeMap<String, Vec<String>>,
    app: &AppHost,
    read: &[(String, String)],
    excluded: &dyn Fn(&str) -> bool,
) -> Vec<(String, String)> {
    if app.project.is_none() {
        return Vec::new();
    }
    let prefix = if app.directory == "." {
        String::new()
    } else {
        format!("{}/", app.directory)
    };
    files
        .iter()
        .filter(|file| file.ends_with(".cs") && file.starts_with(&prefix) && !excluded(file))
        .filter(|file| !read.iter().any(|(read, _)| read == *file))
        // Not a project nested in the AppHost's directory.
        .filter(|file| msbuild::project_directory(projects, file) == app.directory)
        .filter_map(|file| {
            let source = cx.read_source(file).ok()?;
            // Or that declares an enum or extension members, which the catalogs its names come from are.
            let read = ["IDistributedApplicationBuilder", "IResourceBuilder"]
                .iter()
                .any(|word| source.contains(word))
                || declares(&source, "enum", |next| next.is_whitespace())
                || declares(&source, "extension", |next| next == '(' || next == '<');
            read.then(|| (file.clone(), source))
        })
        .collect()
}

/// Whether `source` has the keyword `word` as a word, followed (after any whitespace) by a character `next` accepts.
fn declares(source: &str, word: &str, next: impl Fn(char) -> bool) -> bool {
    source.match_indices(word).any(|(at, _)| {
        let before = source[..at].chars().next_back();
        let rest = &source[at + word.len()..];
        let following = if word == "enum" {
            rest.chars().next()
        } else {
            rest.trim_start().chars().next()
        };
        before.is_none_or(|before| !(before.is_alphanumeric() || before == '_')) && following.is_some_and(&next)
    })
}

/// The project files of `files`: each directory's (`.csproj` files, by directory).
fn project_files(files: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut projects: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files.iter().filter(|file| file.ends_with(".csproj")) {
        projects.entry(parent(file).to_owned()).or_default().push(file.clone());
    }
    projects
}

/// An AppHost in `directory`: its project file, if it has one, and the projects that file references.
fn app_host(cx: &Context, files: &[String], projects: &BTreeMap<String, Vec<String>>, directory: &str) -> Result<AppHost> {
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
        project_files: projects
            .iter()
            .filter_map(|(directory, found)| match found.as_slice() {
                [one] => Some((directory.clone(), one.clone())),
                _ => None,
            })
            .collect(),
        ..AppHost::default()
    };
    if let Some(project) = project {
        let text = cx.read_source(&project)?;
        // The symbols its `#if`s read: what the project file, and the `Directory.Build.props` and `.targets` imported
        // around it, define.
        let read = |file: &str| cx.read_source(file).ok();
        let mut texts = msbuild::imported(files, directory, "Directory.Build.props", read);
        texts.push(text.clone());
        texts.extend(msbuild::imported(files, directory, "Directory.Build.targets", read));
        app.symbols = lexer::Symbols::new(msbuild::defined_symbols(texts.iter().map(String::as_str)));
        for (reference, resource) in references(&text) {
            if resource {
                add_project(&mut app, &reference);
            } else {
                add_reference(&mut app, &reference);
            }
        }
    }
    Ok(app)
}

/// The `Include` of each `<ProjectReference>` an AppHost's project file makes a project resource type of.
#[cfg(test)]
pub(crate) fn project_references(project: &str) -> Vec<String> {
    references(project)
        .into_iter()
        .filter_map(|(reference, resource)| resource.then_some(reference))
        .collect()
}

/// The `Include` of each `<ProjectReference>` of a project file, and whether it makes a project resource type of it
/// (it doesn't with `IsAspireProjectResource="false"`).
fn references(project: &str) -> Vec<(String, bool)> {
    let project = msbuild::without_comments(project);
    msbuild::elements(&project, "ProjectReference")
        .into_iter()
        .filter_map(|attributes| {
            let include = msbuild::attribute(attributes, "Include")?;
            Some((include, !attributes.contains("IsAspireProjectResource=\"false\"")))
        })
        .collect()
}

/// The `#:project` directives of a file-based AppHost.
fn project_directives(app: &mut AppHost, source: &str) {
    for line in source.lines() {
        if let Some(path) = line.trim().strip_prefix("#:project") {
            add_project(app, path.trim());
        }
    }
}

/// Records a project an AppHost references without making it a resource, whose constants it may name.
fn add_reference(app: &mut AppHost, reference: &str) {
    let path = app.project_file(&model::join(&app.directory, reference));
    let directory = if path.ends_with("proj") { parent(&path).to_owned() } else { path };
    if !app.references.contains(&directory) {
        app.references.push(directory);
    }
}

/// Records the `Projects.*` class Aspire generates for a referenced project: its file name with `_` for each
/// character a C# identifier can't hold.
fn add_project(app: &mut AppHost, reference: &str) {
    add_reference(app, reference);
    let path = app.project_file(&model::join(&app.directory, reference));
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
