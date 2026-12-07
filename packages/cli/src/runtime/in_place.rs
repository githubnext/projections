//! Whether a revision can be read in place, in the user's checkout, and whether what an in-place run read stayed the
//! same while it ran.

use std::path::Path;

use anyhow::Result;

use super::{
    Runner,
    revision::{Revision, Storage},
};

/// What an in-place extraction checks afterwards, to tell whether what it read
/// changed while it ran.
pub(super) enum Check {
    /// The working tree, with its tree hash before the run.
    WorkingTree(String),
    /// The checkout's `HEAD`, clean (or, `untracked`, with unmodified tracked files).
    Head { untracked: bool },
}

impl Runner {
    /// How `revision` can be read in place, if it can: the working tree (with
    /// its identity now), or a commit that is the checkout's `HEAD` with a clean
    /// working tree (or, with `--in-place`, unmodified tracked files).
    pub(super) fn in_place(&self, revision: &Revision) -> Result<Option<Check>> {
        match &revision.storage {
            Storage::InPlace(_) => Ok(Some(Check::WorkingTree(self.identity(revision)?))),
            Storage::Temporary(_) => Ok(None),
            Storage::Objects => {
                let root = self.repository_root()?;
                if self.git_text(&root, &["rev-parse", "--is-bare-repository"])? == "true" {
                    return Ok(None);
                }
                let commit = revision.repository["commit"].as_str().unwrap_or_default();
                if self.resolve(&root, "HEAD")? != commit {
                    return Ok(None);
                }
                let check = Check::Head {
                    untracked: self.in_place_allowed,
                };
                Ok(self.head_clean(&root, self.in_place_allowed)?.then_some(check))
            }
        }
    }

    /// Whether the checkout's tracked files (and, unless `untracked`, its
    /// untracked files too) match `HEAD`.
    fn head_clean(&self, root: &Path, untracked: bool) -> Result<bool> {
        let status = self.git(
            root,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                if untracked {
                    "--untracked-files=no"
                } else {
                    "--untracked-files=all"
                },
            ],
            None,
            16 * 1024 * 1024,
        )?;
        Ok(status.is_empty())
    }

    /// Whether what an in-place run read is still what it was before.
    pub(super) fn unchanged(&self, check: &Check) -> Result<bool> {
        match check {
            Check::WorkingTree(tree) => Ok(&self.working_tree()? == tree),
            Check::Head { untracked } => {
                let root = self.repository_root()?;
                let commit = self.resolve(&root, "HEAD")?;
                let current = self.current.lock().expect("revision lock")["commit"].clone();
                Ok(current == commit && self.head_clean(&root, *untracked)?)
            }
        }
    }
}
