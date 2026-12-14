//! A saved extraction's revision (`provenance.revision`): what it was
//! extracted from. A commit revision is clean and names its own commit as its
//! ref, so a saved extraction never claims a branch or tag that may since have
//! moved; a working-tree revision's ref is `working-tree`, whatever its commit
//! and dirty flag. The schema checks each field's shape; these are the rules
//! between them, which the CLI and every host apply through this one check
//! (the `validate-revision` operation, `engine.validateRevision`). The shared
//! corpus, `packages/schemas/fixtures/conformance.json`, holds the cases.

/// The ref a working-tree revision records.
pub const WORKING_TREE: &str = "working-tree";

/// What a revision was extracted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    WorkingTree,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Commit, Kind::WorkingTree];

    /// The kind's name, as a saved revision's `kind`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Commit => "commit",
            Kind::WorkingTree => WORKING_TREE,
        }
    }
}

/// A saved extraction's revision, its fields read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub kind: Kind,
    /// `ref`: the commit itself, or `working-tree`.
    pub reference: String,
    pub commit: String,
    pub dirty: bool,
}

/// Why a revision's fields disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// A commit revision recorded uncommitted changes.
    DirtyCommit,
    /// A commit revision's ref isn't its commit (a branch, a tag, `HEAD`).
    CommitRef,
    /// A working-tree revision's ref isn't `working-tree`.
    WorkingTreeRef,
}

impl Violation {
    /// The revision field the violation is reported at.
    pub fn field(self) -> &'static str {
        match self {
            Violation::DirtyCommit => "dirty",
            Violation::CommitRef | Violation::WorkingTreeRef => "ref",
        }
    }

    /// What's wrong, naming the field it's reported at.
    pub fn message(self) -> &'static str {
        match self {
            Violation::DirtyCommit => {
                "A commit revision must be clean (`dirty: false`): uncommitted changes make it a working-tree revision"
            }
            Violation::CommitRef => "A commit revision's `ref` must be its immutable commit, not a branch, tag or HEAD",
            Violation::WorkingTreeRef => "A working-tree revision's `ref` must be `working-tree`",
        }
    }
}

/// Whether a revision's fields agree: a clean commit named by its commit, or
/// the working tree named `working-tree`.
pub fn check(revision: &Revision) -> Result<(), Violation> {
    match revision.kind {
        Kind::Commit if revision.dirty => Err(Violation::DirtyCommit),
        Kind::Commit if revision.reference != revision.commit => Err(Violation::CommitRef),
        Kind::WorkingTree if revision.reference != WORKING_TREE => Err(Violation::WorkingTreeRef),
        Kind::Commit | Kind::WorkingTree => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn revision(kind: Kind, reference: &str, dirty: bool) -> Revision {
        Revision {
            kind,
            reference: reference.to_owned(),
            commit: COMMIT.to_owned(),
            dirty,
        }
    }

    #[test]
    fn a_clean_commit_named_by_its_commit_is_valid() {
        assert_eq!(check(&revision(Kind::Commit, COMMIT, false)), Ok(()));
    }

    #[test]
    fn a_commit_named_by_anything_else_is_not() {
        for reference in ["main", "HEAD", "refs/heads/main", WORKING_TREE, &COMMIT[..12]] {
            assert_eq!(
                check(&revision(Kind::Commit, reference, false)),
                Err(Violation::CommitRef),
                "{reference}"
            );
        }
    }

    #[test]
    fn a_dirty_commit_is_not() {
        assert_eq!(check(&revision(Kind::Commit, COMMIT, true)), Err(Violation::DirtyCommit));
    }

    #[test]
    fn the_working_tree_is_named_working_tree_whether_or_not_it_is_dirty() {
        for dirty in [false, true] {
            assert_eq!(check(&revision(Kind::WorkingTree, WORKING_TREE, dirty)), Ok(()));
            assert_eq!(check(&revision(Kind::WorkingTree, COMMIT, dirty)), Err(Violation::WorkingTreeRef));
            assert_eq!(check(&revision(Kind::WorkingTree, "main", dirty)), Err(Violation::WorkingTreeRef));
        }
    }

    #[test]
    fn each_violation_names_the_field_it_is_reported_at() {
        for violation in [Violation::DirtyCommit, Violation::CommitRef, Violation::WorkingTreeRef] {
            assert!(violation.message().contains(&format!("`{}", violation.field())), "{violation:?}");
        }
    }
}
