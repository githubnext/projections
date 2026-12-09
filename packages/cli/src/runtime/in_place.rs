//! Whether a revision can be read in place, in the user's checkout, and whether what an in-place run read stayed the
//! same while it ran.

use std::path::Path;

use anyhow::Result;
use serde_json::Value;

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

    /// How `examined` can be read in place for a run of `definition`, from `program`: as [`Runner::in_place`] says,
    /// except that a commit that is the clean checkout's `HEAD` isn't when the checkout lacks what its workspace would
    /// be prepared with ([`Runner::head_lacks_preparation`]).
    pub(super) fn in_place_for(
        &self,
        examined: &Revision,
        program: &Revision,
        definition: &Value,
        files_only: bool,
    ) -> Result<Option<Check>> {
        let check = self.in_place(examined)?;
        if matches!(check, Some(Check::Head { .. })) && self.head_lacks_preparation(examined, program, definition, files_only)? {
            return Ok(None);
        }
        Ok(check)
    }

    /// Whether the clean checkout's `HEAD`, read in place, would lack what a trusted run of `definition` prepares in
    /// any other commit's workspace: the prepare steps its environment (`program`'s) selects aren't all current in the
    /// working tree, as `projections prepare` records each of them for this checkout. Projections never runs prepare steps in the
    /// working tree, so such a `HEAD` is extracted in a workspace and prepared like every other commit, rather than read
    /// from a checkout nobody prepared, whatever the definition's origin (committed, adopted or a proposal). Not when:
    ///
    /// - the run isn't trusted: no workspace would run the steps either;
    /// - the extractor needs nothing prepared (it only reads files, or its environment selects no steps);
    /// - `--in-place` asked to read the checkout as it is, untracked build output and all.
    fn head_lacks_preparation(&self, head: &Revision, program: &Revision, definition: &Value, files_only: bool) -> Result<bool> {
        if !self.trust || files_only || self.in_place_allowed {
            return Ok(false);
        }
        let Some(environment) = self.environment_of(program)? else {
            return Ok(false);
        };
        let selected = super::unprepared::selected(definition, Some(&environment));
        if selected.is_empty() {
            return Ok(false);
        }
        // The clean checkout holds `HEAD`'s files, so their keys are the commit's, from the blobs Git already has.
        let keys = self.prepare_keys(head, &environment)?;
        // Each selected step's own record, as preparing judges it: a step it doesn't select never makes it stale.
        let recorded = self.working_records()?.load();
        Ok(selected
            .iter()
            .any(|step| !crate::environment::current(&recorded["steps"][&step.id], &keys[&step.id])))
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
