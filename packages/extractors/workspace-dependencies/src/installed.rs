//! The installed packages the workspace reaches, their stable identities and
//! the relationships the lockfile records between them.

use crate::Graph;
use crate::declarations::{Declaration, To};
use crate::lockfile::{Installed, Target};
use crate::workspace::Workspace;
use anyhow::Result;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Every installed package a workspace reaches, directly or transitively.
pub(crate) fn reached(installed: &[Installed], declarations: &[Declaration]) -> BTreeSet<usize> {
    let mut reached = BTreeSet::new();
    let mut queue: Vec<usize> = declarations
        .iter()
        .filter_map(|declaration| match declaration.to {
            To::Installed(i) => Some(i),
            _ => None,
        })
        .collect();
    while let Some(next) = queue.pop() {
        if reached.insert(next) {
            for dependency in &installed[next].dependencies {
                if let Some(Target::Package(target)) = dependency.target {
                    queue.push(target);
                }
            }
        }
    }
    reached
}

/// The semver-compatible line a package manager unifies versions within: `2`,
/// `0.4` or `0.0.3`.
fn compatible_line(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();
    match parts.as_slice() {
        ["0", "0", patch, ..] => format!("0.0.{patch}"),
        ["0", minor, ..] => format!("0.{minor}"),
        [major, ..] => (*major).to_owned(),
        [] => version.to_owned(),
    }
}

/// A version's order among others of one name: its numeric core, then its text.
fn version_order(version: &str) -> (Vec<u64>, &str) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    (core.split('.').map(|part| part.parse().unwrap_or(u64::MAX)).collect(), version)
}

/// Stable IDs for the reached installed packages that leave the version out, so
/// an upgrade is one modified package: `package:<name>`. When a name is
/// installed at several versions at once, the copy most packages depend on
/// (declared by the workspace, `declared`, or from other installed packages; the lowest
/// version of those tied) keeps `package:<name>`, so the copy already there
/// keeps its ID when another version appears beside it, and each other copy is
/// `package:<name>@<line>` by semver-compatible line, or by full version if two
/// share a line.
pub(crate) fn identities(installed: &[Installed], reached: &BTreeSet<usize>, declared: &[usize]) -> BTreeMap<usize, String> {
    let mut dependents: BTreeMap<usize, usize> = BTreeMap::new();
    let targets = reached
        .iter()
        .flat_map(|index| &installed[*index].dependencies)
        .filter_map(|dependency| match dependency.target {
            Some(Target::Package(target)) => Some(target),
            _ => None,
        });
    for target in declared.iter().copied().chain(targets) {
        *dependents.entry(target).or_default() += 1;
    }
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for index in reached {
        by_name.entry(&installed[*index].name).or_default().push(*index);
    }
    let mut ids = BTreeMap::new();
    for (name, indexes) in by_name {
        let primary = indexes
            .iter()
            .copied()
            .min_by(|a, b| {
                let count = |index: &usize| dependents.get(index).copied().unwrap_or(0);
                count(b)
                    .cmp(&count(a))
                    .then_with(|| version_order(&installed[*a].version).cmp(&version_order(&installed[*b].version)))
            })
            .expect("a name has an installed package");
        ids.insert(primary, format!("package:{name}"));
        let lines: BTreeSet<String> = indexes.iter().map(|i| compatible_line(&installed[*i].version)).collect();
        for index in indexes.iter().copied().filter(|index| *index != primary) {
            let version = &installed[index].version;
            let suffix = if lines.len() == indexes.len() {
                compatible_line(version)
            } else {
                version.clone()
            };
            ids.insert(index, format!("package:{name}@{suffix}"));
        }
    }
    ids
}

/// The reached installed packages as entities, with the dependencies the
/// lockfile records for each.
pub(crate) struct Transitive<'a> {
    pub installed: &'a [Installed],
    pub reached: &'a BTreeSet<usize>,
    pub ids: &'a BTreeMap<usize, String>,
    pub workspace: &'a Workspace,
    pub lockfile_path: Option<&'a str>,
}

impl Transitive<'_> {
    pub(crate) fn relate(&self, graph: &mut Graph) -> Result<()> {
        let evidence = json!([{"kind":"lockfile","source":self.lockfile_path}]);
        for index in self.reached {
            let package = &self.installed[*index];
            let from = &self.ids[index];
            graph.external.insert(
                from.clone(),
                json!({"id":from,"kind":"external-package","label":package.name,
                    "data":{"version":package.version},"confidence":"authoritative","evidence":evidence}),
            );
            for dependency in &package.dependencies {
                // The target's version is its own data, so a transitive relationship
                // changes only when the requested range does.
                let Some((to, name)) = self.target(dependency.target.as_ref(), &dependency.key) else {
                    // Optional dependencies for other platforms are never installed.
                    if dependency.target.is_none() && dependency.kind != "optionalDependencies" {
                        graph.unresolved.push(json!([from, dependency.kind, dependency.key]));
                    }
                    continue;
                };
                let mut data = json!({"type":dependency.kind});
                if let Some(range) = &dependency.range {
                    data["version"] = json!(range);
                }
                if dependency.key != name {
                    data["alias"] = json!(dependency.key);
                }
                let mut relationship = json!({
                    "id":format!("dependency:{}",serde_json::to_string(&json!([from,dependency.kind,dependency.key]))?),
                    "from":from,"to":to,"kind":dependency.kind,"data":data,
                    "confidence":"authoritative","evidence":evidence
                });
                // A relationship's label is optional but never null: a lockfile entry without a range has none.
                if let Some(range) = &dependency.range {
                    relationship["label"] = json!(range);
                }
                graph.relationships.push(relationship);
            }
        }
        Ok(())
    }

    /// The entity a locked dependency points at, and the name of the package
    /// there; `None` when it points nowhere in the graph.
    fn target<'a>(&'a self, target: Option<&Target>, key: &'a str) -> Option<(String, &'a str)> {
        let workspace = self.workspace;
        match target? {
            Target::Package(target) => Some((self.ids[target].clone(), self.installed[*target].name.as_str())),
            Target::Workspace(directory) => workspace
                .by_directory
                .get(directory.as_str())
                .map(|i| (workspace.package_ids[*i].clone(), key)),
            Target::WorkspaceName => workspace.ids.get(key).map(|i| (workspace.package_ids[*i].clone(), key)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::identities;
    use crate::lockfile::{Dependency, Installed, Target};
    use std::collections::BTreeSet;

    fn package(name: &str, version: &str, uses: &[usize]) -> Installed {
        Installed {
            name: name.to_owned(),
            version: version.to_owned(),
            dependencies: uses
                .iter()
                .map(|target| Dependency {
                    kind: "dependencies",
                    key: "monaco-editor".to_owned(),
                    range: None,
                    target: Some(Target::Package(*target)),
                })
                .collect(),
        }
    }

    /// Each installed package's ID, by name and version.
    fn ids(installed: &[Installed], declared: &[usize]) -> Vec<(String, String)> {
        let reached: BTreeSet<usize> = (0..installed.len()).collect();
        identities(installed, &reached, declared)
            .into_iter()
            .map(|(index, id)| (format!("{}@{}", installed[index].name, installed[index].version), id))
            .collect()
    }

    #[test]
    fn the_copy_already_installed_keeps_its_id_when_another_version_appears_beside_it() {
        // Three workspaces use monaco-editor 0.32.1; then a new workspace uses 0.52.2 beside it.
        let before = [package("monaco-editor", "0.32.1", &[])];
        assert_eq!(
            ids(&before, &[0, 0, 0]),
            [("monaco-editor@0.32.1".to_owned(), "package:monaco-editor".to_owned())]
        );
        let after = [package("monaco-editor", "0.52.2", &[]), package("monaco-editor", "0.32.1", &[])];
        assert_eq!(
            ids(&after, &[1, 1, 1, 0]),
            [
                ("monaco-editor@0.52.2".to_owned(), "package:monaco-editor@0.52".to_owned()),
                ("monaco-editor@0.32.1".to_owned(), "package:monaco-editor".to_owned()),
            ]
        );
        // Installed packages' dependencies count too; with as many dependents each, the lower version keeps it.
        let pulled = [
            package("monaco-editor", "0.32.1", &[]),
            package("monaco-editor", "0.52.2", &[]),
            package("editor-kit", "1.0.0", &[1]),
            package("other-kit", "1.0.0", &[1]),
        ];
        assert_eq!(ids(&pulled, &[0])[0].1, "package:monaco-editor@0.32");
        let tied = [package("monaco-editor", "0.52.2", &[]), package("monaco-editor", "0.32.1", &[])];
        assert_eq!(ids(&tied, &[0, 1])[1].1, "package:monaco-editor");
    }
}
