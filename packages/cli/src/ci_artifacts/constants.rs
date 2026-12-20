//! Sizes CI artifacts are read with.

/// The most characters of a projection's first diagnostic the line saying CI didn't project it keeps
/// ([`crate::runtime::shortened`]): its start and its end, which holds the first error and where the run's log is.
pub(super) const MAX_UNPRODUCED_REASON_CHARS: usize = 300;
