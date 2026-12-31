//! The IDs a built-in gives what it draws, in any revision, which what a script adds never takes.

/// In [`GraphRules::drawn_ids`](crate::GraphRules::drawn_ids), every ID that doesn't start with a namespace of its own:
/// a name of letters, digits, `-` and `_`, then `:` (`team:`). An address (`aws_instance.web`, `/subscriptions/…`)
/// never does.
pub const UNNAMESPACED: &str = "*";

/// In [`GraphRules::drawn_ids`](crate::GraphRules::drawn_ids), every ID that is an address after a namespace: an
/// identifier of letters, digits, `-` and `_`, then `.` (`app:aws_instance.web`), as a built-in that names a
/// declaration by its directory and its address gives one.
pub const DIRECTORY_ADDRESSES: &str = "*:*.*";

/// Whether `text` is an identifier: letters, digits, `-` and `_`.
fn identifier(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Whether `id` is an address after a namespace ([`DIRECTORY_ADDRESSES`]): after any of its `:`, since a directory may
/// hold one (`app:blue:aws_instance.web`) and so may an address's index (`app:aws_instance.web["a:b"]`).
fn directory_address(id: &str) -> bool {
    id.match_indices(':')
        .any(|(at, _)| id[at + 1..].split_once('.').is_some_and(|(head, _)| identifier(head)))
}

/// Whether `id` starts with a namespace of its own ([`UNNAMESPACED`]).
fn namespaced(id: &str) -> bool {
    id.split_once(':').is_some_and(|(name, _)| identifier(name))
}

/// Whether `id` is one of `drawn_ids`: in a namespace one names (`package:`), one of them (`project-root`), with
/// [`UNNAMESPACED`] without a namespace of its own, or with [`DIRECTORY_ADDRESSES`] an address after one.
pub(crate) fn reserved(drawn_ids: &[&str], id: &str) -> bool {
    drawn_ids.iter().any(|drawn| {
        (*drawn == UNNAMESPACED && !namespaced(id))
            || (*drawn == DIRECTORY_ADDRESSES && directory_address(id))
            || id.strip_prefix(*drawn).is_some_and(|rest| drawn.ends_with(':') || rest.is_empty())
    })
}
