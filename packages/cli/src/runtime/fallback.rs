//! Where a comparison looks for a projection's definition when neither compared revision has one, and how it says it
//! found none.

use anyhow::Result;

use super::{Runner, compare::WORKING_TREE};

impl Runner {
    /// Whether this repository has a working tree: a bare one doesn't.
    pub(super) fn has_working_tree(&self) -> Result<bool> {
        Ok(self.git_text(&self.repository_root()?, &["rev-parse", "--is-bare-repository"])? != "true")
    }

    /// The references a comparison can take a definition from when neither compared revision has one, with what to
    /// call each: the working tree, unless the repository is bare, and `HEAD`, once it has a commit.
    pub(super) fn fallback_references(&self) -> Vec<(&'static str, &'static str)> {
        let mut references = Vec::new();
        if self.has_working_tree().unwrap_or(false) {
            references.push((WORKING_TREE, "the working tree"));
        }
        if self.repository_root().is_ok_and(|root| self.resolve(&root, "HEAD").is_ok()) {
            references.push(("HEAD", "HEAD"));
        }
        references
    }

    /// That projection `id` is defined at neither compared revision, nor at any of the `read` places
    /// ([`Runner::fallback_references`]): every place it read, then [`Runner::undefined_note`], when there is one.
    pub(super) fn undefined_message(&self, id: &str, read: &[(&str, &str)]) -> String {
        let revisions = "the base or the head revision";
        let message = match read {
            [] => format!("Projection {id} is not defined at {revisions}"),
            [(_, place)] => format!("Projection {id} is not defined at {revisions}, or {place}"),
            [(_, first), (_, second), ..] => format!("Projection {id} is not defined at {revisions}, {first} or {second}"),
        };
        match &self.undefined_note {
            Some(note) => format!("{message}. {note}"),
            None => message,
        }
    }
}
