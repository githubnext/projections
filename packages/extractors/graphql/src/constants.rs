//! The parser's limits.

/// How deeply list types (`[[Int]]`) and constant lists and objects may nest. Real schemas nest a few levels; the
/// limit keeps a hostile file from exhausting the stack, as a parse error rather than a crash.
pub const MAX_NESTING: usize = 64;
