//! Passes: the steps that turn a revision's JPA mappings into the extraction. [`defaults`] is the `jpa-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Selects the naming `inputs.naming` names, and reads and parses the selected Java and Kotlin sources.
pub const PASS_FILES: &str = "files";
/// Maps the sources' JPA annotations to tables, columns, keys and enums, with the naming strategy's physical names.
pub const PASS_SCHEMA: &str = "schema";
/// Draws each table, its columns, keys and indexes, the foreign keys between them and the enums, as entities.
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

/// The `jpa-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_SCHEMA, |database| database.map()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
    ])
}
