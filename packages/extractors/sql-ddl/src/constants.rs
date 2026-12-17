//! The library's limits.

/// How many statements not read [`crate::Database`] lists in `metadata.skipped`; the rest are counted. A pg_dump of a
/// large database holds thousands of functions and triggers, which would otherwise outweigh its tables.
pub const MAX_LISTED_SKIPPED: usize = 500;

/// How many statements not read, and notes, are reported one diagnostic each; the rest are summed up in one.
pub const MAX_DIAGNOSTICS: usize = 20;
