//! Lending beside a commit's tracked files: where the commit tracks files in a `node_modules` that holds nothing else,
//! the working tree's entries it lacks are linked in one by one, each recorded on its own ([`Linked`]), never in place
//! of an entry the commit tracks; a missing `@scope` directory is made, and recorded, whole.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{Lending, Lent, Linked, Made, entries, link_entry, within, workspace_source};

impl Lent {
    /// Makes what `beside` plans: the `@scope` directories, then the links, in a `node_modules` the commit tracks
    /// files in, `relative` to the repository. Each made is kept for removal; what couldn't be made is said. Returns
    /// what [`Lent::fill`] does.
    pub(super) fn add(&mut self, relative: &str, beside: Beside) -> (Vec<(String, String)>, bool) {
        let mut unmade = BTreeSet::new();
        for (scope, mut made) in beside.scopes {
            match fs::create_dir(&made.directory) {
                Ok(()) => {
                    made.made();
                    self.made.push(Lending::Directory(made));
                }
                Err(error) => {
                    self.failed.push(format!("{relative}/{scope} ({error})"));
                    unmade.insert(scope);
                }
            }
        }
        let mut linked = Vec::new();
        for (entry, link) in beside.links {
            if entry.name.split_once('/').is_some_and(|(scope, _)| unmade.contains(scope)) {
                continue;
            }
            let at = link
                .as_ref()
                .map_or_else(|| beside.directory.join(&entry.name), |link| link.link.clone());
            match link_entry(&entry.target, &at) {
                Ok(()) => {
                    // A link in a scope directory lending made goes with it.
                    if let Some(link) = link {
                        self.made.push(Lending::Link(link));
                    }
                    linked.push(entry);
                }
                Err(error) => self.failed.push(format!("{relative}/{} ({error})", entry.name)),
            }
        }
        self.beside.push(relative.to_owned());
        self.shadowed.extend(beside.shadowed);
        // Not linked, but the working tree's installed packages may import them as the working tree has them.
        let (mut remapped, bin) = self.linked(linked);
        remapped.extend(beside.shadowed_workspaces);
        (remapped, bin)
    }
}

/// One entry of the working tree's `node_modules` to lend: its name (`@scope/name` for a scoped one), what its link
/// points to, and the workspace package it is, if it is one.
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) target: PathBuf,
    pub(super) workspace: Option<Workspace>,
}

/// The repository's own source an entry links to, repository-relative: in the copy, so linked to the copy's, or not.
pub(super) enum Workspace {
    Held(String),
    Unheld(String),
}

/// The entries of the working tree's `node_modules` at `source` (canonical, inside `repository`) to link into the
/// copy at `copy` ([`entries`]): a workspace package to the copy's source when the copy holds it.
pub(super) fn targets(repository: &Path, copy: &Path, source: &Path) -> Vec<Entry> {
    entries(source)
        .into_iter()
        .map(|(name, from)| match workspace_source(repository, &from) {
            Some(path) if within(copy, Path::new(&path)) => Entry {
                name,
                target: copy.join(&path),
                workspace: Some(Workspace::Held(path)),
            },
            Some(path) => Entry {
                name,
                target: from,
                workspace: Some(Workspace::Unheld(path)),
            },
            None => Entry {
                name,
                target: from,
                workspace: None,
            },
        })
        .collect()
}

/// What lending adds to a `node_modules` the commit tracks files in, at `directory`: the `@scope` directories it makes,
/// by name; each entry it links, with the record of its link unless it goes in a scope directory made; and the
/// entries the commit tracks that the working tree also installs, repository-relative, which stay.
pub(super) struct Beside {
    directory: PathBuf,
    scopes: BTreeMap<String, Made>,
    links: Vec<(Entry, Option<Linked>)>,
    shadowed: Vec<String>,
    /// The workspace packages among the entries the commit's own stand in for, `(name, path)`: an installed package in
    /// the working tree's `node_modules` may still import the working tree's.
    shadowed_workspaces: Vec<(String, String)>,
}

impl Beside {
    /// Plans lending `entries` into the copy's `node_modules` at `directory`, `relative` to the repository, in the copy
    /// at `copy`: never in place of anything there.
    pub(super) fn planned(copy: &Path, relative: &str, directory: &Path, entries: Vec<Entry>) -> Self {
        let mut beside = Self {
            directory: directory.to_path_buf(),
            scopes: BTreeMap::new(),
            links: Vec::new(),
            shadowed: Vec::new(),
            shadowed_workspaces: Vec::new(),
        };
        for entry in entries {
            let at = directory.join(&entry.name);
            if fs::symlink_metadata(&at).is_ok() {
                beside.shadow(relative, entry);
                continue;
            }
            let Some((scope, _)) = entry.name.split_once('/') else {
                let link = Linked::planned(copy, at, entry.target.clone());
                beside.links.push((entry, Some(link)));
                continue;
            };
            match fs::symlink_metadata(directory.join(scope)) {
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    beside
                        .scopes
                        .entry(scope.to_owned())
                        .or_insert_with(|| Made::planned(copy, directory.join(scope)));
                    beside.links.push((entry, None));
                }
                Ok(metadata) if metadata.is_dir() && !metadata.is_symlink() => {
                    let link = Linked::planned(copy, at, entry.target.clone());
                    beside.links.push((entry, Some(link)));
                }
                // The commit tracks something else by that scope's name.
                _ => beside.shadow(relative, entry),
            }
        }
        beside.shadowed.sort();
        beside
    }

    /// Notes that the commit's own `entry`, `relative` to the repository, stands in for the working tree's.
    fn shadow(&mut self, relative: &str, entry: Entry) {
        self.shadowed.push(format!("{relative}/{}", entry.name));
        if let Some(Workspace::Held(path) | Workspace::Unheld(path)) = entry.workspace {
            self.shadowed_workspaces.push((entry.name, path));
        }
    }

    /// What it records, before anything is made.
    pub(super) fn recorded(&self) -> impl Iterator<Item = Lending> + '_ {
        let scopes = self.scopes.values().cloned().map(Lending::Directory);
        let links = self.links.iter().filter_map(|(_, link)| link.clone().map(Lending::Link));
        scopes.chain(links)
    }
}
