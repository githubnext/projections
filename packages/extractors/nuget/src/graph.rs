//! The graph stage: each project, its target frameworks, the packages and project references each resolves, and the
//! links between them.

use crate::Dependencies;
use crate::constants::{
    DEPENDS_ON, DIRECT_DEPENDENCY, LIBRARY_PREFIX, PACKAGE, PROJECT, PROJECT_PREFIX, PROJECT_REFERENCE, REFERENCES_PROJECT, RESOLVED,
    TARGET_FRAMEWORK, TARGET_PREFIX, TARGETS,
};
use crate::paths::{joined, labels, located};
use anyhow::Result;
use projections_extractor_sdk::key;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The ID of the project at `path`, relative to the project examined.
pub fn project_id(path: &str) -> String {
    key(&[PROJECT_PREFIX, path])
}

/// The ID of the project at `path`'s target `target` (`net8.0`, `net8.0/linux-x64`).
pub fn target_id(path: &str, target: &str) -> String {
    key(&[TARGET_PREFIX, path, target])
}

/// The ID of the package or project reference named `name` that the project at `path`'s target `target` resolves.
/// NuGet IDs are case-insensitive, and the version is data, so a version bump is one modified package.
pub fn library_id(path: &str, target: &str, name: &str) -> String {
    key(&[LIBRARY_PREFIX, path, target, &name.to_lowercase()])
}

/// The failure of `project`'s assets that this can't read, for `error`.
fn unreadable(project: &crate::Project, error: anyhow::Error) -> anyhow::Error {
    crate::failure::failing(
        "A NuGet assets file isn't one this extractor reads: restore the project again to write it",
        Some(&project.source),
        error,
    )
}

impl Dependencies<'_> {
    /// The graph stage: each project, labelled with its name (and, where several share it, the fewest trailing
    /// directories of its path that tell them apart), each of its targets, the packages and project references each
    /// resolves, their dependencies, the target's direct dependencies, and the project each project reference is.
    pub fn draw(&mut self) -> Result<()> {
        let mut names = vec![];
        for project in &self.projects {
            names.push(project.name().map_err(|error| unreadable(project, error))?.to_owned());
        }
        let paths: Vec<&str> = self.projects.iter().map(|project| project.path.as_str()).collect();
        let labels = labels(&names.iter().map(String::as_str).collect::<Vec<_>>(), &paths);
        // A project reference names the project file relative to the referencing project's directory, which may be outside
        // the projection's (`../Shared/Shared.csproj`): each is matched by its path in the repository. A restored project's,
        // and an imported one's that the import found, is its project file's; one whose import fell back to its assets
        // file's path is the one its assets record, among the repository's files in scope (a sibling's).
        let files: BTreeSet<&str> = self.cx.repository_files()?.iter().map(String::as_str).collect();
        // An import found its project when it resolved its project file rather than falling back to its assets file. Several
        // assets files resolved to one file are that project's (each then identified by its assets file, but at the
        // project's place) when they record the same project; recording different ones, they only end alike.
        let found = |project: &crate::Project| {
            self.restored
                || project.file != project.source
                    && self
                        .projects
                        .iter()
                        .filter(|other| other.file == project.file)
                        .all(|other| recorded(other) == recorded(project))
        };
        let location = |project: &crate::Project| {
            if found(project) {
                self.cx.repository_path(&project.file).ok()
            } else {
                recorded(project).and_then(|recorded| located(&recorded, &files))
            }
        };
        // When the project files aren't in scope (an import scoped to its assets files), the paths the assets record,
        // as each machine wrote them, are matched with each other instead.
        let mut by_path: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut by_recorded: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for project in &self.projects {
            if let Some(path) = location(project) {
                by_path.entry(path).or_default().push(project_id(&project.path));
            }
            if let Some(path) = recorded(project) {
                by_recorded.entry(path).or_default().push(project_id(&project.path));
            }
        }
        let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (name, path) in names.iter().zip(&paths) {
            by_name.entry(name.to_lowercase()).or_default().push(project_id(path));
        }
        let (mut entities, mut relationships) = (vec![], vec![]);
        for ((project, name), label) in self.projects.iter().zip(&names).zip(&labels) {
            let path = project.path.as_str();
            let project_id = project_id(path);
            entities.push(entity(&project_id, PROJECT, label, json!({"name": name, "path": path})));
            for target in project.targets().map_err(|error| unreadable(project, error))? {
                let framework_id = target_id(path, &target.name);
                let data = json!({"framework": target.framework});
                entities.push(entity(&framework_id, TARGET_FRAMEWORK, &target.name, data));
                relationships.push(projections_extractor_sdk::relationship(TARGETS, &project_id, &framework_id));
                let mut packages = BTreeMap::new();
                let mut project_references = BTreeSet::new();
                for library in &target.libraries {
                    let id = library_id(path, &target.name, &library.name);
                    packages.insert(library.name.to_lowercase(), id.clone());
                    let kind = if library.is_project() { PROJECT_REFERENCE } else { PACKAGE };
                    let data = json!({"version": library.version, "target": target.name, "type": library.kind});
                    entities.push(entity(&id, kind, &library.name, data));
                    relationships.push(projections_extractor_sdk::relationship(RESOLVED, &framework_id, &id));
                    if !library.is_project() {
                        continue;
                    }
                    project_references.insert(library.name.to_lowercase());
                    // The project it references, by its path; else by its name, when only one project has it.
                    // `path` can name a project.json beside the project file `msbuildProject` names.
                    // Restored here, a project is where it was restored, so a unique match by repository path stands.
                    // An import's place may only be inferred from how its recorded path ends, so a unique match by the
                    // paths the assets record comes first. Either way, when several projects are at the path (assets
                    // recording different projects that end alike), the other may still tell them apart.
                    let by_reference = library.reference.as_deref().and_then(|relative| {
                        let at =
                            |base: Option<String>, among: &BTreeMap<String, Vec<String>>| among.get(&joined(&base?, relative)?).cloned();
                        let unique = |ids: Option<Vec<String>>| ids.filter(|ids| ids.len() == 1);
                        let (by_location, by_recorded) = (at(location(project), &by_path), at(recorded(project), &by_recorded));
                        let (first, then) = if self.restored {
                            (by_location, by_recorded)
                        } else {
                            (by_recorded, by_location)
                        };
                        // When the first finds several, the other only narrows them: a project it finds that isn't
                        // among them can't be the one the reference names.
                        let narrowed = match (&first, then.clone()) {
                            (Some(candidates), Some(ids)) => Some(ids.into_iter().filter(|id| candidates.contains(id)).collect()),
                            (_, then) => then,
                        };
                        let remaining = narrowed.clone().filter(|ids| first.is_some() && !ids.is_empty());
                        unique(first.clone()).or_else(|| unique(narrowed)).or(remaining).or(first).or(then)
                    });
                    let named = by_name.get(&library.name.to_lowercase());
                    let referenced = match by_reference.as_deref() {
                        Some([only]) => Some(only.clone()),
                        // Several projects at the path: the one with its name, if only one has it among them.
                        Some(several) => match several
                            .iter()
                            .filter(|id| named.is_some_and(|named| named.contains(id)))
                            .collect::<Vec<_>>()[..]
                        {
                            [only] => Some(only.clone()),
                            _ => None,
                        },
                        None => match named.map(Vec::as_slice) {
                            Some([only]) => Some(only.clone()),
                            _ => None,
                        },
                    };
                    if let Some(referenced) = referenced {
                        relationships.push(projections_extractor_sdk::relationship(REFERENCES_PROJECT, &id, &referenced));
                    }
                }
                for library in &target.libraries {
                    let from = &packages[&library.name.to_lowercase()];
                    for dependency in &library.dependencies {
                        let to = &packages[&dependency.to_lowercase()];
                        relationships.push(projections_extractor_sdk::relationship(DEPENDS_ON, from, to));
                    }
                }
                for dependency in &target.direct {
                    let to = &packages[&dependency.to_lowercase()];
                    relationships.push(projections_extractor_sdk::relationship(DIRECT_DEPENDENCY, &framework_id, to));
                }
                // A framework's project references are direct dependencies too: its dependency group names them
                // (`Domain >= 1.0.0`) beside its package references.
                relationships.extend(
                    target
                        .declared
                        .iter()
                        .map(|name| name.to_lowercase())
                        .filter(|name| project_references.contains(name))
                        .map(|name| projections_extractor_sdk::relationship(DIRECT_DEPENDENCY, &framework_id, &packages[&name])),
                );
            }
        }
        // What the lockfile says is drawn as it says it, never as a number: its data in the form the writer reads.
        projections_extractor_sdk::numbers::mark_data(&mut entities);
        projections_extractor_sdk::numbers::mark_data(&mut relationships);
        self.entities.extend(entities);
        self.relationships.extend(relationships);
        Ok(())
    }
}

/// An entity as the built-in draws it: what the restore resolved.
pub(crate) fn entity(id: &str, kind: &str, label: &str, data: serde_json::Value) -> serde_json::Value {
    json!({"id": id, "kind": kind, "label": label, "data": data, "confidence": crate::constants::AUTHORITATIVE})
}

/// The project file `project`'s assets record (`projectPath`, else `projectUniqueName`), as the machine that restored it
/// wrote it, with `/` between its parts (NuGet wrote it, so `\` separates wherever it ran).
fn recorded(project: &crate::Project) -> Option<String> {
    let restore = &project.assets["project"]["restore"];
    let recorded = restore["projectPath"].as_str().or_else(|| restore["projectUniqueName"].as_str())?;
    Some(projections_extractor_sdk::exported_path(recorded))
}
