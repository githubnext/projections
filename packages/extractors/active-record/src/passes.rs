//! Passes: the steps that turn a revision's schema files into the extraction. [`defaults`] is the `rails-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds the schema files and the application's inflections, and reads them.
pub const PASS_FILES: &str = "files";
/// Reads each schema file's declarations, `db/schema.rb`'s with the schema DSL.
pub const PASS_SCHEMAS: &str = "schemas";
/// Draws each table and view, its columns, keys and indexes, the foreign keys between them and the enums, as entities.
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `rails-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_SCHEMAS, |database| database.read_schemas()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
    ])
}
