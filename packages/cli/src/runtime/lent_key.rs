//! The cache key's part for the working tree's installed packages lent to a run ([`super::lending`]): which
//! `node_modules` it is lent, and the lockfile each was installed from, so a run lent other packages isn't served
//! another's extraction.

use anyhow::Result;
use serde_json::{Value, json};

use super::{Runner, revision::Revision};

impl Runner {
    /// The working tree's installed packages a custom extractor's run is lent ([`super::lending::lend`]), for the cache
    /// key: each `node_modules`, repository-relative, with the content of the nearest JavaScript lockfile at or above
    /// it. A run is lent them in a copy of the definition's program from another revision, and, as [`Runner::place`]
    /// decides, in the examined commit's copy or workspace when its dependencies are borrowed. `None` when one has no
    /// such lockfile, so what was lent can't be told apart.
    pub(super) fn lent_identity(&self, examined: &Revision, program: &Revision, definition: &Value) -> Result<Option<Vec<Value>>> {
        if definition["extractor"].is_string() || self.isolation.is_some() || !examined.is_commit() {
            return Ok(Some(Vec::new()));
        }
        let mut files: Vec<String> = Vec::new();
        if program.repository != examined.repository && self.in_place(program)?.is_none() {
            let own = super::placement::program_paths(definition);
            files.extend(program.entries.keys().filter(|path| super::scope::within(&own, path)).cloned());
        }
        if self.in_place_for(examined, program, definition, false)?.is_none() && self.borrows(examined, program, definition)? {
            let scoped = super::placement::scoped_paths(examined, definition);
            let held = |path: &&String| scoped.as_deref().is_none_or(|scope| super::scope::within(scope, path));
            files.extend(examined.entries.keys().filter(held).cloned());
        }
        let root = self.repository_root()?;
        let mut identity = Vec::new();
        for (modules, _) in super::lending::installed(&root, &files)? {
            let Some(lockfile) = nearest_lockfile(&root, &modules) else {
                return Ok(None);
            };
            identity.push(json!([modules, crate::environment::contents(self, &root, &[&lockfile])?]));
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

/// The JavaScript lockfile nearest the working tree's `modules` (a `node_modules`, repository-relative): in its
/// directory or the closest above it that has one.
fn nearest_lockfile(root: &std::path::Path, modules: &str) -> Option<String> {
    let mut directory = std::path::Path::new(modules).parent();
    while let Some(at) = directory {
        for (name, ecosystem) in super::borrowing::LOCKFILES {
            let path = at.join(name);
            if ecosystem == crate::extractors::Ecosystem::JavaScript && root.join(&path).is_file() {
                return Some(path.to_string_lossy().replace('\\', "/"));
            }
        }
        directory = at.parent();
    }
    None
}
