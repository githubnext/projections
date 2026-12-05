//! The packages a Mix project locks: `mix.lock` with the dependencies each
//! `mix.exs` declares (an umbrella's applications too), read from the
//! revision's files with no Elixir, no Mix and no network.

mod mix;
mod term;

use anyhow::{Context as _, Result};
use mix::{Dependency, Locked, Manifest};
use projections_extractor_sdk::{Context, Descriptor, Trust, extraction, input, key, repository_path};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const ID: &str = "mix-dependencies";

const ROOT: &str = "project-root";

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

/// A Mix project: the root, or an umbrella application.
struct Project {
    id: String,
    label: String,
    /// Its directory relative to the root (`.` for the root).
    directory: String,
    manifest: Option<String>,
    version: Option<String>,
    /// `None` when its `deps` are built by code that reading can't follow.
    dependencies: Option<Vec<Dependency>>,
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
    Ok(graph(projects, locked.as_deref(), &lock_path))
}

fn graph(mut projects: Vec<Project>, locked: Option<&[Locked]>, lock_path: &str) -> Value {
    let locked = locked.unwrap_or_default();
    let by_name: BTreeMap<&str, usize> = locked.iter().enumerate().map(|(i, l)| (l.name.as_str(), i)).collect();
    let package_id = |name: &str| key(&["package", name]);
    let project_by_label: BTreeMap<String, String> = projects.iter().map(|p| (p.label.clone(), p.id.clone())).collect();
    let project_by_directory: BTreeMap<String, String> = projects.iter().map(|p| (p.directory.clone(), p.id.clone())).collect();
    let lock_evidence = |line: usize| json!([{"kind": "lockfile", "source": lock_path, "location": {"line": line}}]);

    let mut entities: BTreeMap<String, Value> = BTreeMap::new();
    let mut relationships: BTreeMap<String, Value> = BTreeMap::new();
    let mut unresolved = vec![];
    let mut limitations = vec![];
    let relate = |relationships: &mut BTreeMap<String, Value>, from: &str, to: &str, data: Value, evidence: Value| {
        let id = key(&["depends-on", from, to]);
        let mut relationship = json!({"id": id, "kind": "depends-on", "from": from, "to": to, "data": data, "confidence": "authoritative", "evidence": evidence});
        if let Some(requirement) = relationship["data"]["version"].as_str() {
            relationship["label"] = json!(requirement);
        }
        relationships.entry(id).or_insert(relationship);
    };
    let declared_data = |dependency: &Dependency| {
        let mut data = json!({});
        if let Some(requirement) = &dependency.requirement {
            data["version"] = json!(requirement);
        }
        if !dependency.only.is_empty() {
            data["only"] = json!(dependency.only);
        }
        if dependency.optional {
            data["optional"] = json!(true);
        }
        data
    };

    if let Some(limitation) = guess_root_dependencies(&mut projects, locked) {
        limitations.push(limitation);
    }
    let mut queue: VecDeque<usize> = VecDeque::new();
    for project in &projects {
        for dependency in project.dependencies.iter().flatten() {
            let evidence = json!([{"kind": "manifest", "source": project.manifest.as_deref().unwrap_or(lock_path)}]);
            let sibling = if dependency.in_umbrella {
                project_by_label.get(&dependency.name)
            } else {
                dependency
                    .path
                    .as_deref()
                    .and_then(|path| local(&project.directory, path))
                    .and_then(|directory| project_by_directory.get(&directory))
            };
            let to = if let Some(sibling) = sibling {
                sibling.clone()
            } else if let Some(index) = by_name.get(dependency.name.as_str()) {
                queue.push_back(*index);
                package_id(&dependency.name)
            } else {
                // A path dependency, which Mix never locks, or one the lockfile doesn't have yet: shown with its requirement.
                let id = package_id(&dependency.name);
                let data = match &dependency.path {
                    Some(path) => json!({"source": path}),
                    None => {
                        if !locked.is_empty() && !dependency.in_umbrella {
                            unresolved.push(json!([project.id, dependency.name]));
                        }
                        json!({})
                    }
                };
                entities.entry(id.clone()).or_insert_with(
                    || json!({"id": id, "kind": "package", "label": dependency.name, "data": data, "confidence": "authoritative"}),
                );
                id
            };
            relate(&mut relationships, &project.id, &to, declared_data(dependency), evidence);
        }
    }
    let mut reached = BTreeSet::new();
    while let Some(index) = queue.pop_front() {
        if !reached.insert(index) {
            continue;
        }
        let package = &locked[index];
        for dependency in &package.dependencies {
            match by_name.get(dependency.name.as_str()) {
                Some(target) => {
                    let mut data = declared_data(dependency);
                    data.as_object_mut().unwrap().remove("only");
                    relate(
                        &mut relationships,
                        &package_id(&package.name),
                        &package_id(&dependency.name),
                        data,
                        lock_evidence(package.line),
                    );
                    queue.push_back(*target);
                }
                // An optional dependency nothing else asks for isn't installed.
                None if dependency.optional => {}
                None => unresolved.push(json!([package_id(&package.name), dependency.name])),
            }
        }
    }
    // Locked, but reached from nothing a project declares: a Git dependency's own dependencies (mix.lock doesn't record
    // them), or a lockfile out of date. Kept, under the root project.
    let mut unreached = false;
    for (index, package) in locked.iter().enumerate() {
        if reached.contains(&index) {
            continue;
        }
        unreached = true;
        relate(
            &mut relationships,
            ROOT,
            &package_id(&package.name),
            json!({"indirect": true}),
            lock_evidence(package.line),
        );
        for dependency in &package.dependencies {
            if by_name.contains_key(dependency.name.as_str()) {
                let mut data = declared_data(dependency);
                data.as_object_mut().unwrap().remove("only");
                relate(
                    &mut relationships,
                    &package_id(&package.name),
                    &package_id(&dependency.name),
                    data,
                    lock_evidence(package.line),
                );
            }
        }
    }
    for package in locked {
        let entity = locked_entity(package, lock_evidence(package.line));
        entities.insert(entity["id"].as_str().unwrap_or_default().to_owned(), entity);
    }
    // An umbrella's root that declares nothing of its own is only where its applications live.
    let root_used = unreached || relationships.values().any(|r| r["from"] == ROOT || r["to"] == ROOT);
    for (index, project) in projects.iter().enumerate() {
        if index == 0 && projects.len() > 1 && !root_used {
            continue;
        }
        let entity = project_entity(project);
        entities.insert(project.id.clone(), entity);
    }
    for project in projects.iter().skip(1).filter(|p| p.dependencies.is_none()) {
        limitations.push(format!(
            "{}'s dependencies are built by code that reading can't follow, so its own declarations are left out.",
            project.manifest.as_deref().unwrap_or(&project.directory)
        ));
    }
    if locked.iter().any(|l| l.scm == "git") {
        limitations.push(
            "mix.lock doesn't record what a Git dependency depends on: packages only it needs are drawn from the root project, marked indirect."
                .to_owned(),
        );
    }
    limitations.push(
        "Every dependency is included whatever its environment (`only: :test`, recorded as `only`) or target; mix.exs is read, never run."
            .to_owned(),
    );
    let mut metadata = json!({"unresolved": unresolved, "limitations": limitations});
    if !locked.is_empty() {
        metadata["lockfile"] = json!(lock_path);
    }
    extraction(
        "graph/v0",
        entities.into_values().collect(),
        relationships.into_values().collect(),
        Some(metadata),
    )
}

/// Without a readable deps list, the root depends on what no locked package does: those, at least, Mix only locks
/// because a project declares them. Returns the limitation that says so.
fn guess_root_dependencies(projects: &mut [Project], locked: &[Locked]) -> Option<String> {
    if projects[0].dependencies.is_some() || locked.is_empty() {
        return None;
    }
    let needed: BTreeSet<&str> = locked.iter().flat_map(|l| &l.dependencies).map(|d| d.name.as_str()).collect();
    projects[0].dependencies = Some(
        locked
            .iter()
            .filter(|l| !needed.contains(l.name.as_str()))
            .map(|l| Dependency {
                name: l.name.clone(),
                ..Default::default()
            })
            .collect(),
    );
    Some(format!(
        "{}'s dependencies are built by code that reading can't follow, so the project depends on the locked packages no other package depends on.",
        projects[0].manifest.as_deref().unwrap_or("mix.exs")
    ))
}

/// A locked package's entity: its version, source, Git commit and how it was asked for, Hex package and managers.
fn locked_entity(package: &Locked, evidence: Value) -> Value {
    let mut data = json!({});
    if let Some(version) = &package.version {
        data["version"] = json!(version);
    }
    if let Some(source) = &package.source {
        data["source"] = json!(source);
    }
    if let Some(revision) = &package.revision {
        data["revision"] = json!(revision);
    }
    for (option, value) in &package.git {
        data[option] = json!(value);
    }
    if let Some(name) = &package.package {
        data["package"] = json!(name);
    }
    if !matches!(package.scm.as_str(), "hex" | "git") {
        data["scm"] = json!(package.scm);
    }
    if !package.managers.is_empty() {
        data["managers"] = json!(package.managers);
    }
    json!({"id": key(&["package", &package.name]), "kind": "package", "label": package.name, "data": data, "confidence": "authoritative", "evidence": evidence})
}

fn project_entity(project: &Project) -> Value {
    let mut data = json!({"path": project.directory});
    if let Some(version) = &project.version {
        data["version"] = json!(version);
    }
    let mut entity = json!({"id": project.id, "kind": "project", "label": project.label, "data": data, "confidence": "authoritative"});
    if let Some(manifest) = &project.manifest {
        entity["evidence"] = json!([{"kind": "manifest", "source": manifest}]);
    }
    entity
}

/// The directory relative to the root that a path dependency of the project in `directory` names, when it's inside.
fn local(directory: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(if parts.is_empty() { ".".to_owned() } else { parts.join("/") })
}
