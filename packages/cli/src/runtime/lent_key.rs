//! The cache key's part for the working tree's installed packages lent to a run ([`super::lending`]): which
//! `node_modules` it is lent, and the lockfile each was installed from, so a run lent other packages isn't served
//! another's extraction.

use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use super::{Runner, revision::Revision};

impl Runner {
    /// The working tree's installed packages a custom extractor's run is lent ([`super::lending::lend`]), for the cache
    /// key: each `node_modules`, repository-relative, with the content of the nearest JavaScript lockfile at or above
    /// it. A run is lent them in a copy of the definition's program from another revision, and, as [`Runner::place`]
    /// decides, in the examined commit's copy or workspace when its dependencies are borrowed. `None`, so the run isn't
    /// cached, when what it loads can't be told from the key: a `node_modules` no lockfile pins, a workspace package
    /// whose source the copy doesn't hold (it loads the working tree's), or one an installed package may import
    /// ([`depended_on`]).
    pub(super) fn lent_identity(&self, examined: &Revision, program: &Revision, definition: &Value) -> Result<Option<Vec<Value>>> {
        if definition["extractor"].is_string() || self.isolation.is_some() || !examined.is_commit() {
            return Ok(Some(Vec::new()));
        }
        let mut copies: Vec<Vec<String>> = Vec::new();
        if program.repository != examined.repository && self.in_place(program)?.is_none() {
            let own = super::placement::program_paths(definition);
            copies.push(
                program
                    .entries
                    .keys()
                    .filter(|path| super::scope::within(&own, path))
                    .cloned()
                    .collect(),
            );
        }
        if self.in_place_for(examined, program, definition, false)?.is_none() && self.borrows(examined, program, definition)? {
            let scoped = super::placement::scoped_paths(examined, definition);
            let held = |path: &&String| scoped.as_deref().is_none_or(|scope| super::scope::within(scope, path));
            copies.push(examined.entries.keys().filter(held).cloned().collect());
        }
        let root = self.repository_root()?;
        let canonical = std::fs::canonicalize(&root)?;
        let mut identity = Vec::new();
        for files in &copies {
            for (modules, source) in super::lending::installed(&root, files)? {
                let Some(lockfile) = nearest_lockfile(&root, &modules) else {
                    return Ok(None);
                };
                let mut remapped = Vec::new();
                for (name, from) in super::lending::entries(&source) {
                    let Some(path) = super::lending::workspace_source(&canonical, &from) else {
                        continue;
                    };
                    if !holds(files, &path) {
                        return Ok(None);
                    }
                    remapped.push(name);
                }
                if !remapped.is_empty() && depended_on(&root, &modules, &remapped) {
                    return Ok(None);
                }
                identity.push(json!([modules, crate::environment::contents(self, &root, &[&lockfile])?]));
            }
        }
        Ok(Some(identity))
    }

    /// Whether a custom extractor's run on the commit `examined`, away from the checkout, borrows the working tree's
    /// dependencies: it reads only files, or neither prepare steps nor the runner's own install put the commit's there.
    fn borrows(&self, examined: &Revision, program: &Revision, definition: &Value) -> Result<bool> {
        if crate::environment::reads_files(definition) {
            return Ok(true);
        }
        if self.trust
            && let Some(environment) = self.environment_of(program)?
            && !crate::environment::selected(definition, &environment.prepare).is_empty()
        {
            return Ok(false);
        }
        let differing = self.borrowed_lockfiles_for(examined, definition)?;
        Ok(!(self.trust && self.node_install(examined, definition, &differing).is_some()))
    }
}

/// Whether a copy holding `files` (repository-relative) holds the directory `path`.
fn holds(files: &[String], path: &str) -> bool {
    path.is_empty()
        || files
            .iter()
            .any(|file| file.strip_prefix(path).is_some_and(|rest| rest.starts_with('/')))
}

/// The JavaScript lockfile nearest the working tree's `modules` (a `node_modules`, repository-relative): in its
/// directory or the closest above it that has one, chosen as [`super::install::LOCKFILES`] orders them.
fn nearest_lockfile(root: &Path, modules: &str) -> Option<String> {
    let mut directory = Path::new(modules).parent();
    while let Some(at) = directory {
        let found = super::install::LOCKFILES
            .iter()
            .map(|name| at.join(name))
            .find(|path| root.join(path).is_file());
        if let Some(path) = found {
            return Some(path.to_string_lossy().replace('\\', "/"));
        }
        directory = at.parent();
    }
    None
}

/// Whether an installed package in the working tree's `modules` (repository-relative) may import one of the workspace
/// packages `names`: Node resolves that import from where the installed package really is, the working tree, so it
/// loads the working tree's source. Told from an npm lockfile, which says each installed package's dependencies; with
/// any other lockfile, or none, it may.
pub(super) fn depended_on(root: &Path, modules: &str, names: &[String]) -> bool {
    let Some(lockfile) = nearest_lockfile(root, modules) else {
        return true;
    };
    if !["npm-shrinkwrap.json", "package-lock.json"]
        .iter()
        .any(|name| lockfile.ends_with(name))
    {
        return true;
    }
    let locked = std::fs::read(root.join(&lockfile)).ok();
    let Some(locked) = locked.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) else {
        return true;
    };
    let Some(packages) = locked["packages"].as_object() else {
        return true;
    };
    packages
        .iter()
        .filter(|(key, entry)| key.contains("node_modules/") && entry["link"] != true)
        .any(|(_, entry)| {
            ["dependencies", "optionalDependencies", "peerDependencies"]
                .iter()
                .any(|field| names.iter().any(|name| entry[*field].get(name.as_str()).is_some()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npm_shrinkwrap_comes_before_package_lock() {
        let root = tempfile::tempdir().unwrap();
        for name in ["package-lock.json", "npm-shrinkwrap.json"] {
            std::fs::write(root.path().join(name), "{}").unwrap();
        }
        assert_eq!(
            nearest_lockfile(root.path(), "node_modules").as_deref(),
            Some("npm-shrinkwrap.json")
        );
    }
}
