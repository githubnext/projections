//! The workspace's member packages, selected the way the manager selects them,
//! and their stable identities.

use crate::manager::Manager;
use crate::{lockfile, patterns};
use anyhow::{Result, bail};
use projections_extractor_sdk::{Context, object, strings, text};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) struct Package {
    /// Directory relative to the workspace root; empty for the root.
    pub directory: String,
    pub manifest_path: String,
    pub manifest: Value,
}

pub(crate) struct Workspace {
    /// The root package first, then members by directory.
    pub packages: Vec<Package>,
    /// Package name to index.
    pub ids: BTreeMap<String, usize>,
    /// Each package's entity ID.
    pub package_ids: Vec<String>,
    /// Each package's name as its relationships' IDs say it declares them (see `identities`).
    pub owners: Vec<String>,
    /// Directory to package index.
    pub by_directory: BTreeMap<String, usize>,
}

/// The workspace patterns the manager reads: pnpm reads pnpm-workspace.yaml,
/// npm and Yarn read package.json `workspaces`.
pub(crate) fn selection(
    manager: Manager,
    root_manifest: &Value,
    read_text: &dyn Fn(&str) -> Result<Option<String>>,
) -> Result<patterns::Selection> {
    let declared = match manager {
        Manager::Pnpm => pnpm_patterns(read_text)?,
        _ => match root_manifest.get("workspaces") {
            Some(v) if v.is_object() => match v.get("packages") {
                Some(packages) => strings(packages, "package.json workspaces.packages")?,
                None => vec![],
            },
            Some(v) => strings(v, "package.json workspaces")?,
            None => vec![],
        },
    };
    patterns::Selection::new(&declared, manager != Manager::YarnClassic)
}

fn pnpm_patterns(read_text: &dyn Fn(&str) -> Result<Option<String>>) -> Result<Vec<String>> {
    let Some(yaml) = read_text("pnpm-workspace.yaml")? else {
        return Ok(vec![]);
    };
    let value = lockfile::yaml(&yaml, "pnpm-workspace.yaml")?;
    match value.get("packages") {
        Some(v) if !v.is_null() => strings(v, "pnpm-workspace.yaml packages"),
        _ => Ok(vec![]),
    }
}

impl Workspace {
    /// Reads the root package and every selected member's manifest.
    pub(crate) fn read(cx: &Context, files: &[String], base: &str, selection: &patterns::Selection, root: Package) -> Result<Self> {
        let mut directories: Vec<String> = files
            .iter()
            .filter_map(|file| file.strip_prefix(base))
            .filter_map(|file| file.strip_suffix("/package.json"))
            .filter(|directory| !directory.split('/').any(|s| s == "node_modules"))
            .filter(|directory| selection.matches(directory))
            .map(str::to_owned)
            .collect();
        directories.sort();
        let mut packages = vec![root];
        for directory in directories {
            let manifest_path = format!("{base}{directory}/package.json");
            let manifest = cx.read_json(&manifest_path)?;
            object(&manifest, &manifest_path)?;
            packages.push(Package {
                directory,
                manifest_path,
                manifest,
            });
        }
        let Identities { ids, package_ids, owners } = identities(&packages)?;
        let by_directory = packages.iter().enumerate().map(|(i, p)| (p.directory.clone(), i)).collect();
        Ok(Self {
            packages,
            ids,
            package_ids,
            owners,
            by_directory,
        })
    }

    pub(crate) fn version(&self, index: usize) -> Option<String> {
        self.packages[index].manifest["version"].as_str().map(str::to_owned)
    }

    pub(crate) fn entities(&self) -> Vec<Value> {
        self.packages
            .iter()
            .zip(&self.package_ids)
            .map(|(package, id)| {
                let label = match package.manifest["name"].as_str() {
                    Some(name) => name,
                    None if package.directory.is_empty() => "(workspace root)",
                    None => &package.directory,
                };
                let mut data = json!({"workspaceMember":true,"path":if package.directory.is_empty() {"."} else {&package.directory}});
                if let Some(version) = package.manifest["version"].as_str() {
                    data["version"] = json!(version);
                }
                json!({"id":id,"kind":"package","label":label,"data":data,"confidence":"authoritative",
                    "evidence":[{"kind":"manifest","source":package.manifest_path}]})
            })
            .collect()
    }
}

struct Identities {
    ids: BTreeMap<String, usize>,
    package_ids: Vec<String>,
    owners: Vec<String>,
}

/// Package identity is its name; versions are data. Where a name can't identify a package, its place does: an unnamed
/// member (npm's `private: true` without `name`) is `workspace:./<directory>` (a package name never starts with `.`), and
/// a root whose name a member also uses is `workspace-root`, the member keeping the name and the name referring to it. A
/// package's owner, which its relationships' IDs name, is its name, `.` for the root identified as `workspace-root`, and
/// `./<directory>` for an unnamed member. Two members with one name are an error.
fn identities(packages: &[Package]) -> Result<Identities> {
    let names = packages
        .iter()
        .map(|package| match package.manifest.get("name") {
            Some(v) if !v.is_null() => Ok(Some(text(v, &format!("{}: name", package.manifest_path))?.to_owned())),
            _ => Ok(None),
        })
        .collect::<Result<Vec<Option<String>>>>()?;
    let mut ids: BTreeMap<String, usize> = BTreeMap::new();
    for (index, name) in names.iter().enumerate().skip(1) {
        let Some(name) = name else { continue };
        if let Some(first) = ids.insert(name.clone(), index) {
            bail!(
                "Duplicate workspace package name \"{name}\": {} and {} both use it. Workspace members are identified by name, so each needs its own; rename one",
                packages[first].manifest_path,
                packages[index].manifest_path
            );
        }
    }
    // The root keeps its name unless a member uses it too.
    let root = names[0].as_ref().filter(|name| !ids.contains_key(*name));
    if let Some(name) = root {
        ids.insert(name.clone(), 0);
    }
    let mut package_ids = vec![];
    let mut owners = vec![];
    for (index, (package, name)) in packages.iter().zip(&names).enumerate() {
        let (id, owner) = match name {
            Some(name) if index > 0 || root.is_some() => (format!("workspace:{name}"), name.clone()),
            _ if index == 0 => ("workspace-root".to_owned(), ".".to_owned()),
            _ => {
                let place = format!("./{}", package.directory);
                if let Some(other) = ids.get(&place) {
                    bail!(
                        "{} is named \"{place}\", the identity of the unnamed workspace package in {}: name one of them",
                        packages[*other].manifest_path,
                        package.directory
                    );
                }
                (format!("workspace:{place}"), place)
            }
        };
        package_ids.push(id);
        owners.push(owner);
    }
    Ok(Identities { ids, package_ids, owners })
}
