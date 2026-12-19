//! Passes: the steps that turn a revision's Prisma schema into the extraction. [`defaults`] is the `prisma-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds the schema files and reads them.
pub const PASS_FILES: &str = "files";
/// Parses each schema file into its blocks, with their documentation comments.
pub const PASS_PARSE: &str = "parse";
/// Resolves the files' blocks into one validated data model.
pub const PASS_RESOLVE: &str = "resolve";
/// Draws each table and view, its columns, keys and indexes, the relations between them and the enums, as entities.
pub const PASS_ENTITIES: &str = "entities";
/// Draws the definition's conventions (`inputs.conventions`) on the entities: nothing without them.
pub const PASS_CONVENTIONS: &str = "conventions";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `prisma-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_PARSE, |database| database.parse()),
        Pass::new(PASS_RESOLVE, |database| database.resolve()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
        Pass::new(PASS_CONVENTIONS, crate::conventions::run),
    ])
}
