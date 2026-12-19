//! Lending a copy the working tree's installed packages: a run whose dependencies are borrowed from the working tree
//! (a temporary copy, or a workspace that didn't install the commit's own) links the working tree's `node_modules`
//! into it, so a Node extractor's imports, and those of the project's modules it loads from `repository.root`, resolve
//! as they do in place, whatever runs the extractor (`node`, `npx tsx`). What the extractor reads of the examined
//! revision is still only what `repository.root` gives it: installed packages aren't files of the revision.
//!
//! Nothing may write through a link into the working tree's packages. A link is never made over a `node_modules` the
//! copy already has (one a commit's own install put there, which wins), and a leased workspace, which keeps ignored
//! files between runs and may later install a commit's own packages, never keeps one: the links are removed when the
//! run ends ([`Lent`]'s drop), and those an interrupted run left are removed when the workspace is next leased
//! ([`reclaim`]), before anything installs or prepares there.

use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Result;
use serde_json::{Value, json};

/// The links one run lent a copy, `(link, target)` each, removed when it is dropped, before the copy or workspace that
/// holds them is released; and the record a leased workspace keeps of them until then.
#[must_use = "the links are removed when it is dropped"]
pub(super) struct Lent {
    links: Vec<(PathBuf, PathBuf)>,
    record: Option<PathBuf>,
}

impl Drop for Lent {
    fn drop(&mut self) {
        for (link, target) in &self.links {
            unlink(link, target);
        }
        if let Some(record) = &self.record {
            let _ = fs::remove_file(record);
        }
    }
}

/// Lends the copy at `copy` the working tree's installed packages: each `node_modules` the working tree at `repository`
/// has in a directory that holds one of `files` (the copy's, repository-relative) or is above it, linked at the same
/// path in the copy, unless the copy has one there already. `record`, for a leased workspace, is where the links are
/// recorded before they are made, so [`reclaim`] removes them should the run not end normally.
pub(super) fn lend(repository: &Path, copy: &Path, files: &[String], record: Option<&Path>) -> Result<Lent> {
    let mut links = Vec::new();
    let mut seen = BTreeSet::new();
    for path in files {
        let mut directory = Path::new(path).parent();
        while let Some(at) = directory {
            if !seen.insert(at.to_path_buf()) {
                break;
            }
            let modules = at.join("node_modules");
            let (link, target) = (copy.join(&modules), repository.join(&modules));
            // Only in a real directory of the copy (not through a link out of it), and only where it has none.
            let within = fs::symlink_metadata(copy.join(at)).is_ok_and(|metadata| metadata.is_dir());
            let free = fs::symlink_metadata(&link).is_err_and(|error| error.kind() == ErrorKind::NotFound);
            if within && free && target.is_dir() {
                links.push((link, target));
            }
            directory = at.parent();
        }
    }
    if let Some(record) = record.filter(|_| !links.is_empty()) {
        let listed: Vec<Value> = links.iter().map(|(link, target)| json!({"link": link, "target": target})).collect();
        fs::write(record, serde_json::to_vec(&listed)?)?;
    }
    let mut lent = Lent {
        links: Vec::new(),
        record: record.map(Path::to_path_buf),
    };
    for (link, target) in links {
        // Without a link (Windows without the privilege to make one), the run goes ahead without them.
        if link_directory(&target, &link).is_ok() {
            lent.links.push((link, target));
        }
    }
    Ok(lent)
}

/// Removes the links a run recorded at `record` and didn't remove (it was interrupted), each only while it is still the
/// link that run made, and the record.
pub(crate) fn reclaim(record: &Path) {
    let Ok(bytes) = fs::read(record) else { return };
    // A record cut short was being written when the run stopped, before it made any link.
    let Ok(listed) = serde_json::from_slice::<Vec<Value>>(&bytes) else {
        let _ = fs::remove_file(record);
        return;
    };
    for entry in &listed {
        if let (Some(link), Some(target)) = (entry["link"].as_str(), entry["target"].as_str()) {
            unlink(Path::new(link), Path::new(target));
        }
    }
    let _ = fs::remove_file(record);
}

/// Removes `link` if it is a link to `target`, never what it points to.
fn unlink(link: &Path, target: &Path) {
    if fs::read_link(link).is_ok_and(|read| read == target) && fs::remove_file(link).is_err() {
        // A directory link on Windows is removed as a directory, which removes the link alone.
        let _ = fs::remove_dir(link);
    }
}

#[cfg(unix)]
fn link_directory(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_directory(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leased_workspace_keeps_no_link_an_interrupted_run_lent_it() {
        let repository = tempfile::tempdir().unwrap();
        let copy = tempfile::tempdir().unwrap();
        fs::create_dir_all(repository.path().join("node_modules/left-pad")).unwrap();
        fs::create_dir_all(repository.path().join("app/node_modules")).unwrap();
        fs::create_dir_all(copy.path().join("app")).unwrap();
        // The copy's own install wins over the working tree's.
        fs::create_dir_all(copy.path().join("app/node_modules")).unwrap();
        let record = copy.path().join("lent.json");
        let files = ["app/index.js".to_owned()];
        let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
        let link = copy.path().join("node_modules");
        assert_eq!(fs::read_link(&link).unwrap(), repository.path().join("node_modules"));
        assert!(!fs::symlink_metadata(copy.path().join("app/node_modules")).unwrap().is_symlink());
        // Interrupted: the links stay, and the next lease reclaims them, leaving what they pointed to.
        std::mem::forget(lent);
        reclaim(&record);
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(!record.exists());
        assert!(repository.path().join("node_modules/left-pad").is_dir());
        // A run that ends removes its own.
        drop(lend(repository.path(), copy.path(), &files, Some(&record)).unwrap());
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(repository.path().join("node_modules/left-pad").is_dir());
    }
}
