//! Lending a copy the working tree's installed packages: a run whose dependencies are borrowed from the working tree
//! (a temporary copy, or a workspace that didn't install the commit's own) links the working tree's `node_modules`
//! into it, so a Node extractor's imports, and those of the project's modules it loads from `repository.root`, resolve
//! as they do in place, whatever runs the extractor (`node`, `npx tsx`). What the extractor reads of the examined
//! revision is still only what `repository.root` gives it: installed packages aren't files of the revision.
//!
//! The links are the working tree's own `node_modules`, not copies. No step the runner manages (a prepare step, an
//! install, a workspace's checkout, copying build outputs) runs while they exist: a link is never made over a
//! `node_modules` the copy already has (one a commit's own install put there, which wins), only inside the copy's
//! own directories and only to a `node_modules` inside the repository; and a leased workspace, which keeps ignored
//! files between runs and may later install a commit's own packages, never keeps one. Its links are recorded before
//! they're made, removed when the run ends ([`Lent`]'s drop), and those that remain (an interrupted run, a link that
//! couldn't be removed) are removed when the slot is next leased, which fails rather than go ahead when one can't be
//! ([`reclaim`]).

use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// One `node_modules` lent: `relative` to the repository, linked at `link` to the working tree's, `target`.
struct Link {
    relative: String,
    link: PathBuf,
    target: PathBuf,
}

/// The links one run lent a copy, removed when it is dropped, before the copy or workspace that holds them is
/// released; the record a leased workspace keeps of them until then; and those that couldn't be made.
#[must_use = "the links are removed when it is dropped"]
pub(super) struct Lent {
    links: Vec<Link>,
    /// Each `node_modules` that couldn't be linked, repository-relative, and why.
    failed: Vec<String>,
    record: Option<PathBuf>,
}

impl Lent {
    /// The run's limitation when a `node_modules` couldn't be linked (Windows without the privilege to make one):
    /// the extractor's imports there don't resolve the working tree's packages.
    pub(super) fn limitation(&self) -> Option<String> {
        (!self.failed.is_empty()).then(|| {
            format!(
                "The working tree's installed packages couldn't be linked into the copy ({}), so a Node extractor's imports there don't resolve them. On Windows, turn on Developer Mode or grant the privilege to create symbolic links.",
                self.failed.join(", ")
            )
        })
    }

    /// The packages lent that are links into the repository's own source (an npm workspace package, say) which
    /// `allowed` doesn't admit (repository-relative), as `name → path`: each entry of a lent `node_modules`, and of its
    /// `@scope` directories, that is a link resolving inside `repository`, outside any `node_modules`.
    pub(super) fn linked_source(&self, repository: &Path, allowed: impl Fn(&str) -> bool) -> Vec<String> {
        let Ok(repository) = fs::canonicalize(repository) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for link in &self.links {
            let mut entries: Vec<(String, PathBuf)> = Vec::new();
            for entry in fs::read_dir(&link.target).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let real_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
                if name.starts_with('@') && real_directory {
                    for scoped in fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                        entries.push((format!("{name}/{}", scoped.file_name().to_string_lossy()), scoped.path()));
                    }
                } else {
                    entries.push((name, entry.path()));
                }
            }
            for (name, path) in entries {
                if !fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_symlink()) {
                    continue;
                }
                let Some(relative) = fs::canonicalize(&path)
                    .ok()
                    .and_then(|resolved| relative_to(&repository, &resolved))
                else {
                    continue;
                };
                if !relative.split('/').any(|part| part == "node_modules") && !allowed(&relative) {
                    found.push(format!("{name} → {}", if relative.is_empty() { "." } else { &relative }));
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        let remaining: Vec<&Link> = self.links.iter().filter(|link| !unlink(&link.link, &link.target)).collect();
        if let Some(record) = &self.record {
            if remaining.is_empty() {
                let _ = fs::remove_file(record);
            } else {
                // Kept, so the next lease removes them before anything installs there, or refuses to go ahead.
                let _ = write_record(record, remaining.iter().map(|link| (link.link.as_path(), link.target.as_path())));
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

/// Lends the copy at `copy` the working tree's installed packages ([`installed`]): each linked at the same path in
/// the copy, where every directory on the way is one of the copy's own (not a link) and it has no `node_modules`
/// already. `record`, for a leased workspace, is where the links are recorded before they are made, so [`reclaim`]
/// removes any the run leaves.
pub(super) fn lend(repository: &Path, copy: &Path, files: &[String], record: Option<&Path>) -> Result<Lent> {
    let mut planned = Vec::new();
    for (relative, target) in installed(repository, files)? {
        let link = copy.join(&relative);
        let parent = Path::new(&relative).parent().unwrap_or(Path::new(""));
        let free = fs::symlink_metadata(&link).is_err_and(|error| error.kind() == ErrorKind::NotFound);
        if free && within(copy, parent) {
            planned.push(Link { relative, link, target });
        }
    }
    if let Some(record) = record.filter(|_| !planned.is_empty()) {
        write_record(record, planned.iter().map(|link| (link.link.as_path(), link.target.as_path())))?;
    }
    let mut lent = Lent {
        links: Vec::new(),
        failed: Vec::new(),
        record: record.map(Path::to_path_buf),
    };
    for link in planned {
        match link_directory(&link.target, &link.link) {
            Ok(()) => lent.links.push(link),
            Err(error) => lent.failed.push(format!("{} ({error})", link.relative)),
        }
    }
    Ok(lent)
}

/// Removes the links recorded at `record` that a run lent a leased workspace and didn't remove, each only while it is
/// still the link that run made, then the record. When one can't be removed (or the record can't be read), it stays
/// recorded and this fails: nothing may check out, install or prepare there while a link into the working tree's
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
        let (Some(link), Some(target)) = (entry["link"].as_str(), entry["target"].as_str()) else {
            bail!(unresolved(record, "its record of them can't be read"));
        };
        if !unlink(Path::new(link), Path::new(target)) {
            remaining.push((PathBuf::from(link), PathBuf::from(target)));
        }
    }
    if remaining.is_empty() {
        return match fs::remove_file(record) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    write_record(record, remaining.iter().map(|(link, target)| (link.as_path(), target.as_path())))?;
    let links: Vec<String> = remaining.iter().map(|(link, _)| link.display().to_string()).collect();
    bail!(unresolved(record, &format!("these couldn't be removed: {}", links.join(", "))))
}

/// Why a leased workspace can't be used: links into the working tree's packages may remain in it.
fn unresolved(record: &Path, why: &str) -> String {
    format!(
        "A workspace may still hold links into the working tree's node_modules that an earlier run lent it ({why}; recorded in {}), so nothing runs there until they're gone. Run `projections workspace clean`, which removes the workspace without following them, or remove each link itself (not what it points to)",
        record.display()
    )
}

/// Writes the record of `links` (`(link, target)`), whole or not at all.
fn write_record<'a>(record: &Path, links: impl Iterator<Item = (&'a Path, &'a Path)>) -> Result<()> {
    let listed: Vec<Value> = links.map(|(link, target)| json!({"link": link, "target": target})).collect();
    let partial = record.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&listed)?)?;
    fs::rename(&partial, record)?;
    Ok(())
}

/// Removes `link` if it is a link to `target`, never what it points to. Whether it is gone: removed, never there, or
/// not that link (a directory an install made, say).
fn unlink(link: &Path, target: &Path) -> bool {
    match fs::symlink_metadata(link) {
        Err(error) => error.kind() == ErrorKind::NotFound,
        Ok(metadata) if !metadata.is_symlink() => true,
        Ok(_) if fs::read_link(link).is_ok_and(|read| read != target) => true,
        // A directory link on Windows is removed as a directory, which removes the link alone.
        Ok(_) => fs::remove_file(link).is_ok() || fs::remove_dir(link).is_ok(),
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
fn link_directory(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_directory(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_leased_workspace_keeps_no_link_an_interrupted_run_lent_it() {
        let repository = tempfile::tempdir().unwrap();
        let copy = tempfile::tempdir().unwrap();
        let installed = fs::canonicalize(repository.path()).unwrap().join("node_modules");
        fs::create_dir_all(installed.join("left-pad")).unwrap();
        fs::create_dir_all(repository.path().join("app").join("node_modules")).unwrap();
        fs::create_dir_all(copy.path().join("app")).unwrap();
        // The copy's own install wins over the working tree's.
        fs::create_dir_all(copy.path().join("app").join("node_modules")).unwrap();
        let record = copy.path().join("lent.json");
        let files = ["app/index.js".to_owned()];
        let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
        let link = copy.path().join("node_modules");
        assert_eq!(fs::read_link(&link).unwrap(), installed);
        assert!(
            !fs::symlink_metadata(copy.path().join("app").join("node_modules"))
                .unwrap()
                .is_symlink()
        );
        // Interrupted: the links stay, and the next lease reclaims them, leaving what they pointed to.
        std::mem::forget(lent);
        reclaim(&record).unwrap();
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(!record.exists());
        assert!(installed.join("left-pad").is_dir());
        // A run that ends removes its own.
        drop(lend(repository.path(), copy.path(), &files, Some(&record)).unwrap());
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(installed.join("left-pad").is_dir());
    }

    #[test]
    fn a_link_that_cannot_be_removed_stays_recorded_and_stops_the_lease() {
        use std::os::unix::fs::PermissionsExt;
        let repository = tempfile::tempdir().unwrap();
        let copy = tempfile::tempdir().unwrap();
        let slot = tempfile::tempdir().unwrap();
        fs::create_dir_all(repository.path().join("node_modules")).unwrap();
        let record = slot.path().join("lent.json");
        let files = ["index.js".to_owned()];
        // The copy's directory can't be written, so the link in it can't be removed.
        let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
        fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o500)).unwrap();
        drop(lent);
        let error = reclaim(&record).unwrap_err();
        fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert!(format!("{error:#}").contains("projections workspace clean"), "{error:#}");
        assert!(record.exists());
        reclaim(&record).unwrap();
        assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
        assert!(!record.exists());
    }

    #[test]
    fn a_link_that_cannot_be_made_is_said_not_claimed() {
        use std::os::unix::fs::PermissionsExt;
        let repository = tempfile::tempdir().unwrap();
        let copy = tempfile::tempdir().unwrap();
        fs::create_dir_all(repository.path().join("node_modules")).unwrap();
        fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o500)).unwrap();
        let lent = lend(repository.path(), copy.path(), &["index.js".to_owned()], None).unwrap();
        fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert!(lent.links.is_empty());
        let limitation = lent.limitation().unwrap();
        assert!(
            limitation.contains("node_modules (") && limitation.contains("Developer Mode"),
            "{limitation}"
        );
    }

    #[test]
    fn nothing_is_lent_through_a_link_or_from_outside_the_repository() {
        let repository = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let copy = tempfile::tempdir().unwrap();
        // A working-tree node_modules that is a link out of the repository isn't lent.
        fs::create_dir_all(outside.path().join("node_modules")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("node_modules"), repository.path().join("node_modules")).unwrap();
        // Nor one whose way in the copy passes a link out of it.
        fs::create_dir_all(repository.path().join("a").join("b").join("node_modules")).unwrap();
        std::os::unix::fs::symlink(outside.path(), copy.path().join("a")).unwrap();
        let lent = lend(repository.path(), copy.path(), &["a/b/index.js".to_owned()], None).unwrap();
        assert!(lent.links.is_empty() && lent.failed.is_empty());
        assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
        assert!(fs::symlink_metadata(outside.path().join("b")).is_err());
    }
}
