//! Finding what a borrowing run must account for beyond the directories above the revision's files: whether a
//! `node_modules` holds only what the revision tracks, and each `node_modules` in a directory it tracks nothing in.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use super::{Install, Stale, Tracked, cleanup, untracked};

/// Whether the `node_modules` at `directory` in the copy at `root`, `relative` to it as the working tree has it, is one
/// the revision (`listed`) tracks files in that holds nothing else: no install's packages, nor anything an earlier run
/// left. Not when it, or a directory in it, can't be read.
pub(in crate::runtime::lending) fn only_tracked(root: &Path, directory: &Path, relative: &str, listed: &Tracked<'_>) -> bool {
    let mut modules = relative.to_owned();
    if !listed.holds(&modules)
        && let Some(cased) = listed.cased(&modules, root, directory)
    {
        modules = cased;
    }
    let mut found = Vec::new();
    listed.holds(&modules) && untracked(root, directory, &modules, listed, &mut found).is_ok() && found.is_empty()
}

/// Each `node_modules` in a directory of the workspace at `root` the revision tracks nothing in (`seen` holds the
/// directories it does, repository-relative), an ignored one such as generated output, where Node resolves the imports
/// of what was generated there first: with the directory holding it. Found walking the workspace's own directories,
/// never through a link, into another file system, into another repository (a submodule, a nested checkout: whatever
/// holds a `.git`), or into a `node_modules` or `.git`. A directory the revision tracks files in is told by identity as
/// well as spelling, as a case-insensitive file system may spell it another way, and so is a `node_modules` (one spelled
/// `Node_Modules` there is the one Node reads). One `kept` keeps, giving the lockfile it was installed from (an install
/// the run could use, left in a directory a sparse checkout no longer holds), is left alone, and returned with it.
pub(super) fn ignored(
    root: &Path,
    seen: &BTreeSet<PathBuf>,
    kept: impl Fn(&str, &Path) -> Option<String>,
) -> Result<(Stale, Vec<(String, String)>)> {
    let device = cleanup::device(root);
    let mounts: BTreeSet<PathBuf> = super::super::mounts::mount_points()
        .context(
            "Cannot read where file systems are mounted, so packages an earlier run left can't be told apart from another file system's",
        )?
        .into_iter()
        .collect();
    let tracked: BTreeSet<_> = seen
        .iter()
        .filter_map(|directory| cleanup::identity(&root.join(directory)))
        .collect();
    let (mut found, mut keeping) = (Vec::new(), Vec::new());
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        let holds_tracked = seen.contains(&relative) || cleanup::identity(&directory).is_some_and(|identity| tracked.contains(&identity));
        let unreadable = || format!("Cannot read {}, which may hold packages an earlier run left", directory.display());
        for entry in fs::read_dir(&directory).with_context(unreadable)? {
            let entry = entry.with_context(unreadable)?;
            let name = entry.file_name();
            if modules(&directory, &name, &entry.path()) {
                // Another repository checked out there (whatever holds a `.git`) isn't packages a run left.
                // Only a real directory: a link there is removed itself, never its target.
                let real = entry.file_type().is_ok_and(|kind| kind.is_dir());
                let nested = real && fs::symlink_metadata(entry.path().join(".git")).is_ok();
                if !holds_tracked && !nested {
                    let slashed = super::super::slashed(&relative);
                    match kept(&slashed, &entry.path()) {
                        Some(lockfile) => keeping.push((super::super::slashed(&relative.join(&name)), lockfile)),
                        None => found.push((entry.path(), slashed)),
                    }
                }
                continue;
            }
            if name == ".git" || !entry.file_type().with_context(unreadable)?.is_dir() {
                continue;
            }
            let path = entry.path();
            let nested = fs::symlink_metadata(path.join(".git")).is_ok();
            let mount = !mounts.is_empty() && fs::canonicalize(&path).is_ok_and(|canonical| mounts.contains(&canonical));
            if !nested && !mount && cleanup::device(&path) == device {
                pending.push(relative.join(name));
            }
        }
    }
    found.sort();
    keeping.sort();
    Ok((found, keeping))
}

/// Whether the entry `name` at `path` in `directory` is the `node_modules` Node reads there: so named, or another
/// spelling of it that a case-insensitive file system holds as that one.
fn modules(directory: &Path, name: &std::ffi::OsStr, path: &Path) -> bool {
    let other_case =
        || cleanup::identity(&directory.join("node_modules")).is_some_and(|identity| cleanup::identity(path) == Some(identity));
    name == "node_modules" || (name.to_str().is_some_and(|name| name.eq_ignore_ascii_case("node_modules")) && other_case())
}

/// The lockfile of the install recorded in `installs` that `matches` and made the `node_modules` at `path` in the
/// directory `relative` of the workspace at `root`, if one did: its directory told by identity as well as spelling, as
/// a case-insensitive file system may spell it another way.
pub(super) fn current_install(
    root: &Path,
    installs: &[Install],
    matches: &impl Fn(&str, &str) -> bool,
    relative: &str,
    path: &Path,
) -> Option<String> {
    let real = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && !metadata.is_symlink());
    let at = cleanup::identity(&root.join(relative));
    let same = |directory: &str| directory == relative || (at.is_some() && cleanup::identity(&root.join(directory)) == at);
    installs
        .iter()
        .find(|install| real && same(&install.directory) && matches(&install.lockfile, &install.blob))
        .map(|install| install.lockfile.clone())
}
