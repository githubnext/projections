//! Lending a copy the working tree's installed packages: a run whose dependencies are borrowed from the working tree
//! (a temporary copy, or a workspace that didn't install the commit's own) gets a `node_modules` of its own in each
//! directory where the working tree has one, its entries links to the working tree's, so a Node extractor's imports,
//! and those of the project's modules it loads from `repository.root`, resolve as they do in place, whatever runs the
//! extractor (`node`, `npx tsx`). An entry that is the repository's own source (an npm workspace package, linked to
//! `packages/model`) is linked to the copy's instead, when the copy holds it, so the examined revision's source is
//! what it loads, not the working tree's.
//!
//! The packages are the working tree's own, not copies. No step the runner manages (a prepare step, an install, a
//! workspace's checkout, copying build outputs) runs while they're lent: nothing is lent where the copy already has a
//! `node_modules` (one a commit's own install put there, which wins), only inside the copy's own directories and only
//! from a `node_modules` inside the repository; and a leased workspace, which keeps ignored files between runs and
//! may later install a commit's own packages, never keeps one. The directories lent are recorded before they're made,
//! removed (never following a link) when the run ends ([`Lent`]'s drop), and those that remain (an interrupted run,
//! one that couldn't be removed) are removed when the slot is next leased, which fails rather than go ahead when one
//! can't be ([`reclaim`]).

use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// How many links that couldn't be made a limitation names.
const NAMED_FAILURES: usize = 3;

/// What one run lent a copy: the `node_modules` directories it made there, removed when it is dropped, before the copy
/// or workspace that holds them is released; the record a leased workspace keeps of them until then; the links that
/// couldn't be made; and the packages linked to the working tree's source because the copy doesn't hold it.
#[must_use = "what was lent is removed when it is dropped"]
pub(super) struct Lent {
    made: Vec<PathBuf>,
    /// Each link that couldn't be made, repository-relative, and why.
    failed: Vec<String>,
    /// Each package linked to the repository's own source that the copy doesn't hold: `(name, path)`.
    unheld: Vec<(String, String)>,
    /// The workspace packages linked to the copy's source that an installed package, linked to the working tree's,
    /// may import: Node resolves that import from the working tree, where the installed package really is.
    transitive: Vec<String>,
    record: Option<PathBuf>,
}

impl Lent {
    /// What the run's limitations say about what was lent: links that couldn't be made (Windows without the privilege
    /// to make them), whose imports don't resolve, and packages that load the working tree's source.
    pub(super) fn limitations(&self) -> Vec<String> {
        let mut limitations = Vec::new();
        if !self.failed.is_empty() {
            let more = self.failed.len().saturating_sub(NAMED_FAILURES);
            let mut named = self.failed[..self.failed.len().min(NAMED_FAILURES)].join(", ");
            if more > 0 {
                named.push_str(&format!(" and {more} more"));
            }
            limitations.push(format!(
                "The working tree's installed packages couldn't all be linked into the copy ({named}), so a Node extractor's imports of those don't resolve. On Windows, turn on Developer Mode or grant the privilege to create symbolic links."
            ));
        }
        if !self.transitive.is_empty() {
            limitations.push(format!(
                "Installed packages that import the repository's own workspace packages ({}) resolve them from the working tree, where they are installed, so those imports may load the working tree's source rather than this revision's.",
                self.transitive.join(", ")
            ));
        }
        if !self.unheld.is_empty() {
            limitations.push(format!(
                "Installed packages that are the repository's own source the copy doesn't hold load the working tree's: {}.",
                self.linked_source(|_| false).join(", ")
            ));
        }
        limitations
    }

    /// The packages lent that load the repository's own source from the working tree, because the copy doesn't hold
    /// it, which `allowed` doesn't admit (repository-relative), as `name → path`.
    pub(super) fn linked_source(&self, allowed: impl Fn(&str) -> bool) -> Vec<String> {
        let mut found: Vec<String> = self
            .unheld
            .iter()
            .filter(|(_, path)| !allowed(path))
            .map(|(name, path)| format!("{name} → {}", if path.is_empty() { "." } else { path }))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// Links the entries of the working tree's `node_modules` at `source` (canonical, inside `repository`) into
    /// `directory`, the copy's, `relative` to the repository: each `@scope` directory's one level deeper. Returns the
    /// workspace packages it linked to the copy's source.
    fn fill(&mut self, repository: &Path, copy: &Path, relative: &str, source: &Path, directory: &Path) -> Vec<String> {
        let mut remapped = Vec::new();
        for (name, from) in entries(source) {
            let to = directory.join(&name);
            if let Some((scope, _)) = name.split_once('/')
                && fs::symlink_metadata(directory.join(scope)).is_err()
                && let Err(error) = fs::create_dir(directory.join(scope))
            {
                self.failed.push(format!("{relative}/{scope} ({error})"));
                continue;
            }
            let target = match workspace_source(repository, &from) {
                Some(path) if within(copy, Path::new(&path)) => {
                    remapped.push(name.clone());
                    copy.join(&path)
                }
                Some(path) => {
                    self.unheld.push((name.clone(), path));
                    from
                }
                None => from,
            };
            if let Err(error) = link_entry(&target, &to) {
                self.failed.push(format!("{relative}/{name} ({error})"));
            }
        }
        remapped
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        let remaining: Vec<&Path> = self.made.iter().map(PathBuf::as_path).filter(|made| !remove(made)).collect();
        if let Some(record) = &self.record {
            if remaining.is_empty() {
                let _ = fs::remove_file(record);
            } else {
                // Kept, so the next lease removes them before anything installs there, or refuses to go ahead.
                let _ = write_record(record, remaining.into_iter());
            }
        }
    }
}

/// The working tree's `node_modules` a copy holding `files` (repository-relative) borrows: each in a directory that
/// holds one of them or is above it, repository-relative, with where it really is. Only one that is a directory inside
/// the repository, followed through any link, is lent.
pub(super) fn installed(repository: &Path, files: &[String]) -> Result<Vec<(String, PathBuf)>> {
    let canonical = fs::canonicalize(repository).with_context(|| format!("Cannot resolve {}", repository.display()))?;
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for path in files {
        let mut directory = Path::new(path).parent();
        while let Some(at) = directory {
            if !seen.insert(at.to_path_buf()) {
                break;
            }
            directory = at.parent();
            if !plain(at) {
                continue;
            }
            let modules = at.join("node_modules");
            if let Ok(target) = fs::canonicalize(repository.join(&modules))
                && target.starts_with(&canonical)
                && target.is_dir()
            {
                found.push((modules.to_string_lossy().replace('\\', "/"), target));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Lends the copy at `copy` the working tree's installed packages ([`installed`]): a `node_modules` of the copy's own
/// at the same path, its entries linked ([`Lent::fill`]), where every directory on the way is one of the copy's own
/// (not a link) and it has no `node_modules` already. `record`, for a leased workspace, is where the directories made
/// are recorded before they are made, so [`reclaim`] removes any the run leaves.
pub(super) fn lend(repository: &Path, copy: &Path, files: &[String], record: Option<&Path>) -> Result<Lent> {
    let canonical = fs::canonicalize(repository).with_context(|| format!("Cannot resolve {}", repository.display()))?;
    let mut planned = Vec::new();
    for (relative, source) in installed(repository, files)? {
        let directory = copy.join(&relative);
        let parent = Path::new(&relative).parent().unwrap_or(Path::new(""));
        let free = fs::symlink_metadata(&directory).is_err_and(|error| error.kind() == ErrorKind::NotFound);
        if free && within(copy, parent) {
            planned.push((relative, source, directory));
        }
    }
    if let Some(record) = record.filter(|_| !planned.is_empty()) {
        write_record(record, planned.iter().map(|(_, _, directory)| directory.as_path()))?;
    }
    let mut lent = Lent {
        made: Vec::new(),
        failed: Vec::new(),
        unheld: Vec::new(),
        transitive: Vec::new(),
        record: record.map(Path::to_path_buf),
    };
    for (relative, source, directory) in planned {
        match fs::create_dir(&directory) {
            Ok(()) => {
                lent.made.push(directory.clone());
                let remapped = lent.fill(&canonical, copy, &relative, &source, &directory);
                if !remapped.is_empty() && super::lent_key::depended_on(repository, &relative, &remapped) {
                    lent.transitive.extend(remapped);
                }
            }
            Err(error) => lent.failed.push(format!("{relative} ({error})")),
        }
    }
    Ok(lent)
}

/// The entries of the working tree's `node_modules` at `source`, by name: each `@scope` directory's one level deeper,
/// as `@scope/name`.
pub(super) fn entries(source: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(source).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('@') && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            for scoped in fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                found.push((format!("{name}/{}", scoped.file_name().to_string_lossy()), scoped.path()));
            }
        } else {
            found.push((name, entry.path()));
        }
    }
    found
}

/// The repository's own source an installed package `from` is (an npm workspace package), repository-relative: a link
/// that resolves inside `repository` (canonical), outside any `node_modules`.
pub(super) fn workspace_source(repository: &Path, from: &Path) -> Option<String> {
    if !fs::symlink_metadata(from).is_ok_and(|metadata| metadata.is_symlink()) {
        return None;
    }
    let resolved = fs::canonicalize(from).ok()?;
    relative_to(repository, &resolved).filter(|path| !path.split('/').any(|part| part == "node_modules"))
}

/// Removes the `node_modules` directories recorded at `record` that a run lent a leased workspace and didn't remove,
/// never following a link, then the record. When one can't be removed (or the record can't be read), it stays
/// recorded and this fails: nothing may check out, install or prepare there while links into the working tree's
/// packages may remain.
pub(crate) fn reclaim(record: &Path) -> Result<()> {
    let bytes = match fs::read(record) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| unresolved(record, "its record of them can't be read")),
    };
    let listed: Vec<Value> = serde_json::from_slice(&bytes).with_context(|| unresolved(record, "its record of them can't be read"))?;
    let mut remaining = Vec::new();
    for entry in &listed {
        let Some(made) = entry["directory"].as_str() else {
            bail!(unresolved(record, "its record of them can't be read"));
        };
        if !remove(Path::new(made)) {
            remaining.push(PathBuf::from(made));
        }
    }
    if remaining.is_empty() {
        return match fs::remove_file(record) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    write_record(record, remaining.iter().map(PathBuf::as_path))?;
    let made: Vec<String> = remaining.iter().map(|made| made.display().to_string()).collect();
    bail!(unresolved(record, &format!("these couldn't be removed: {}", made.join(", "))))
}

/// Why a leased workspace can't be used: links into the working tree's packages may remain in it.
fn unresolved(record: &Path, why: &str) -> String {
    format!(
        "A workspace may still hold links into the working tree's node_modules that an earlier run lent it ({why}; recorded in {}), so nothing runs there until they're gone. Run `projections workspace clean`, which removes the workspace without following them, or remove each of those node_modules directories itself (not what its links point to)",
        record.display()
    )
}

/// Writes the record of the `node_modules` directories made, whole or not at all.
fn write_record<'a>(record: &Path, made: impl Iterator<Item = &'a Path>) -> Result<()> {
    let listed: Vec<Value> = made.map(|directory| json!({"directory": directory})).collect();
    let partial = record.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&listed)?)?;
    fs::rename(&partial, record)?;
    Ok(())
}

/// Removes the directory `made` and the links in it, never what they point to. Whether it is gone: removed, never
/// there, or not a directory any more (a link someone put there instead, which isn't followed).
fn remove(made: &Path) -> bool {
    match fs::symlink_metadata(made) {
        Err(error) => error.kind() == ErrorKind::NotFound,
        Ok(metadata) if metadata.is_symlink() || !metadata.is_dir() => true,
        // Removing a directory removes the links in it, not their targets.
        Ok(_) => fs::remove_dir_all(made).is_ok(),
    }
}

/// Whether `relative` is a plain relative path: only named components.
fn plain(relative: &Path) -> bool {
    relative.components().all(|component| matches!(component, Component::Normal(_)))
}

/// Whether `relative` (a plain path) is a directory of `copy`'s own: it and every directory on the way to it a real
/// directory, never a link out of it.
fn within(copy: &Path, relative: &Path) -> bool {
    let mut path = copy.to_path_buf();
    plain(relative)
        && relative.components().all(|component| {
            path.push(component);
            fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir() && !metadata.is_symlink())
        })
}

/// `path` relative to `root` (both canonical), with `/` separators; `None` outside it.
fn relative_to(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    Some(relative.to_string_lossy().replace('\\', "/"))
}

#[cfg(unix)]
fn link_entry(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// On Windows a link to a directory and one to a file are different kinds.
#[cfg(windows)]
fn link_entry(target: &Path, link: &Path) -> std::io::Result<()> {
    if fs::metadata(target).is_ok_and(|metadata| metadata.is_dir()) {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

#[cfg(all(test, unix))]
mod tests;
