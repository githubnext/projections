//! The names and limits of the `inputs.conventions` shape.

/// The definition input that holds a built-in's conventions.
pub const INPUT: &str = "conventions";

/// The shared section of data fields: a data key, the kinds of item it is drawn on, and where its value comes from.
pub const FIELDS: &str = "fields";
/// The shared database section: how an ORM names the tables and columns it derives.
pub const NAMING: &str = "naming";

/// A `fields` entry's list of the kinds of item it is drawn on.
pub const ON: &str = "on";
/// A `fields` entry's documentation tag.
pub const TAG: &str = "tag";
/// A `fields` entry's CEL hook, which was removed: a definition that still gives one is told to use a stage instead.
pub const VALUE: &str = "value";

/// `naming`'s rule for table names.
pub const TABLES: &str = "tables";
/// `naming`'s rule for column names.
pub const COLUMNS: &str = "columns";
/// A naming rule's text before the name.
pub const PREFIX: &str = "prefix";
/// A naming rule's text after the name.
pub const SUFFIX: &str = "suffix";
/// A naming rule's case.
pub const CASE: &str = "case";
/// A naming rule's CEL hook, which was removed: a definition that still gives one is told to use a stage instead.
pub const NAME: &str = "name";

/// `case`'s values.
pub const SNAKE: &str = "snake";
pub const CAMEL: &str = "camel";
pub const PASCAL: &str = "pascal";

/// The longest data key, tag, prefix or suffix a convention may name, in characters, as the schema counts them.
pub const MAX_NAME_LENGTH: usize = 128;
/// The most entries a `fields` section may hold.
pub const MAX_FIELDS: usize = 256;
