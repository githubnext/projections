//! The library's limits.

/// How many characters of an unresolved declaration's first line its label shows: enough to tell which call it is,
/// while a long object literal written on one line doesn't fill the row.
pub const MAX_LABEL_CHARS: usize = 80;
