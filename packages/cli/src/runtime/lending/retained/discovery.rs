//! Finding what a borrowing run must account for beyond the directories above the revision's files: whether a
//! `node_modules` holds only what the revision tracks, and each `node_modules` in a directory it tracks nothing in.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use super::{Stale, Tracked, cleanup, untracked};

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
/// well as spelling, as a case-insensitive file system may spell it another way. One `kept` keeps (an install the run
/// could use, left in a directory a sparse checkout no longer holds) is left alone.
pub(super) fn ignored(root: &Path, seen: &BTreeSet<PathBuf>, kept: impl Fn(&str, &Path) -> bool) -> Result<Stale> {
    let device = cleanup::device(root);
    let mounts: BTreeSet<PathBuf> = super::super::mounts::mount_points().into_iter().collect();
    let tracked: BTreeSet<_> = seen
        .iter()
        .filter_map(|directory| cleanup::identity(&root.join(directory)))
        .collect();
    let mut found = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        let holds_tracked = seen.contains(&relative) || cleanup::identity(&directory).is_some_and(|identity| tracked.contains(&identity));
        let unreadable = || format!("Cannot read {}, which may hold packages an earlier run left", directory.display());
        for entry in fs::read_dir(&directory).with_context(unreadable)? {
            let entry = entry.with_context(unreadable)?;
            let name = entry.file_name();
            if name == "node_modules" {
                let slashed = super::super::slashed(&relative);
                if !holds_tracked && !kept(&slashed, &entry.path()) {
                    found.push((entry.path(), slashed));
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
    Ok(found)
}
