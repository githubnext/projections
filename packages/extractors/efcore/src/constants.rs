//! The library's names and fixed texts.

/// The built-in this library is the core of; the helper reads its facts whatever the ID of the definition that runs it.
pub const EXTRACTOR: &str = "efcore-schema";

/// The schema it writes.
pub const SCHEMA: &str = "database/v0";

/// Draws each table, its columns and their `contains` links ([`crate::tables`]).
pub const PASS_TABLES: &str = "tables";
/// Draws each table's primary key and unique keys, and their column links ([`crate::keys`]).
pub const PASS_KEYS: &str = "keys";
/// Draws each table's indexes, and their column links ([`crate::indexes`]).
pub const PASS_INDEXES: &str = "indexes";
/// Draws each table's check constraints ([`crate::checks`]).
pub const PASS_CHECKS: &str = "checks";
/// Draws each table's foreign keys, as relationships to the tables they reference ([`crate::relations`]).
pub const PASS_RELATIONS: &str = "relations";
/// Writes the limitations ([`crate::limitations`]).
pub const PASS_LIMITATIONS: &str = "limitations";

/// How sure the built-in is of every item: EF Core's own model holds it.
pub const AUTHORITATIVE: &str = "authoritative";

/// What every extraction says it is not.
pub const LIMITATION: &str =
    "Relational IModel, not a live database inspection; views, sequences and provider-specific annotations are not represented.";

/// The prefix of a table's ID.
pub const TABLE_PREFIX: &str = "table:";
/// The prefix of a relationship's ID that isn't a foreign key's.
pub const EDGE_PREFIX: &str = "edge:";

/// A table's kind.
pub const TABLE: &str = "table";
/// A column's kind.
pub const COLUMN: &str = "column";
/// A primary key's kind.
pub const PRIMARY_KEY: &str = "primary-key";
/// A unique key's kind.
pub const UNIQUE_KEY: &str = "unique-key";
/// An index's kind.
pub const INDEX: &str = "index";
/// A check constraint's kind.
pub const CHECK_CONSTRAINT: &str = "check-constraint";
/// A foreign key's kind, a relationship from its table to the table it references.
pub const RELATION: &str = "relation";

/// A table's link to each of its columns.
pub const CONTAINS: &str = "contains";
/// A table's link to each of its keys and check constraints.
pub const CONSTRAINT: &str = "constraint";
/// A key's link to each of its columns.
pub const KEY_COLUMN: &str = "key-column";
/// An index's link to each of its columns.
pub const INDEX_COLUMN: &str = "index-column";

/// The characters System.Text.Json's default encoder writes escaped, beside control characters and every
/// non-ASCII one, in the JSON parts of an ID.
pub const ESCAPED: [char; 7] = ['"', '&', '\'', '+', '<', '>', '`'];
/// The last control character, and DEL, which System.Text.Json's default encoder writes escaped too.
pub const LAST_CONTROL: char = '\u{1f}';
pub const DELETE: char = '\u{7f}';
/// The most UTF-16 code units one character takes.
pub const UTF16_UNITS: usize = 2;
