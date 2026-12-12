//! Every workspace strategy that can hold a commit for a definition when the one chosen can't (`none`, as on a disk too
//! full for a copy): each that applies, cheapest first, with what it copies, so the reader picks the one that fits.

use super::revision::named_paths;

/// What decides which strategies apply to a definition.
pub(super) struct Remedies<'a> {
    /// Its scope, repository-relative (`effective_scope`), when it reads less than the whole revision.
    pub(super) scope: Option<&'a [String]>,
    /// Whether it declares that scope itself (`execution.scope`), rather than its inputs or project implying it.
    pub(super) declared: bool,
    /// Whether the repository's filesystem clones copy-on-write.
    pub(super) clones: bool,
}

/// The strategies that apply, as `--workspace` options in words, cheapest first:
///
/// 1. `sparse` when the definition reads a scope: it checks out only that.
/// 2. `clone` where the filesystem clones copy-on-write: a full checkout whose copies share their blocks.
/// 3. `worktree`, always: a full checkout.
pub(super) fn strategies(remedies: &Remedies<'_>) -> String {
    let mut options = Vec::new();
    if let Some(scope) = remedies.scope {
        let named = if remedies.declared { "execution.scope" } else { "scope" };
        options.push(format!("--workspace sparse copies only its {named} ({})", named_paths(scope)));
    }
    if remedies.clones {
        options.push("--workspace clone copies the checkout copy-on-write".to_owned());
    }
    let worktree = "--workspace worktree";
    if options.is_empty() {
        worktree.to_owned()
    } else {
        format!("{}, or {worktree}", options.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::{Remedies, strategies};

    #[test]
    fn a_definition_with_a_scope_is_offered_sparse_first() {
        let scope = ["packages/twenty-server".to_owned()];
        let scoped = Remedies {
            scope: Some(&scope),
            declared: true,
            clones: false,
        };
        assert_eq!(
            strategies(&scoped),
            "--workspace sparse copies only its execution.scope (packages/twenty-server), or --workspace worktree"
        );
        let whole = Remedies {
            scope: None,
            declared: false,
            clones: true,
        };
        assert_eq!(
            strategies(&whole),
            "--workspace clone copies the checkout copy-on-write, or --workspace worktree"
        );
        let neither = Remedies {
            scope: None,
            declared: false,
            clones: false,
        };
        assert_eq!(strategies(&neither), "--workspace worktree");
    }
}
