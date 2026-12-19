//! Passes: the steps that turn a revision's schema modules and migrations into the extraction. [`defaults`] is the
//! `ecto-schema` built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the sources that may declare or configure schemas.
pub const PASS_FILES: &str = "files";
/// Reads the schema modules the sources declare, their blocks with the schema DSL ([`Database::dsl`]).
pub const PASS_SCHEMAS: &str = "schemas";
/// Applies the migrations, in order, for their indexes and check constraints.
pub const PASS_MIGRATIONS: &str = "migrations";
/// Draws each table, its columns, keys and indexes, and the foreign keys between them, as entities.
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

/// The `ecto-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_SCHEMAS, |database| database.read_schemas()),
        Pass::new(PASS_MIGRATIONS, |database| database.apply_migrations()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
    ])
}
