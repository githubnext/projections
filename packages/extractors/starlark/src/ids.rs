//! The IDs a built-in gives what it draws, in any revision, which what a script adds never takes.

/// In [`GraphRules::drawn_ids`](crate::GraphRules::drawn_ids), every ID that doesn't start with a namespace of its own:
/// a name of letters, digits, `-` and `_`, then `:` (`team:`). An address (`aws_instance.web`, `/subscriptions/…`)
/// never does.
pub const UNNAMESPACED: &str = "*";

/// Whether `id` starts with a namespace of its own ([`UNNAMESPACED`]).
fn namespaced(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

/// Whether `id` is one of `drawn_ids`: in a namespace one names (`package:`), one of them (`project-root`), or, with
/// [`UNNAMESPACED`], without a namespace of its own.
pub(crate) fn reserved(drawn_ids: &[&str], id: &str) -> bool {
    drawn_ids.iter().any(|drawn| {
        (*drawn == UNNAMESPACED && !namespaced(id)) || id.strip_prefix(*drawn).is_some_and(|rest| drawn.ends_with(':') || rest.is_empty())
    })
}
