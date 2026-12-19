//! Stages: the steps that turn a revision's schema modules and migrations into the extraction. [`defaults`] is the
//! `ecto-schema` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the sources that may declare or configure schemas.
pub const STAGE_FILES: &str = "ecto-schema/files";
/// Reads the schema modules the sources declare, their blocks with the schema DSL ([`Database::dsl`]).
pub const STAGE_SCHEMAS: &str = "ecto-schema/schemas";
/// Applies the migrations, in order, for their indexes and check constraints.
pub const STAGE_MIGRATIONS: &str = "ecto-schema/migrations";
/// Draws each table, its columns, keys and indexes, and the foreign keys between them, as entities.
pub const STAGE_ENTITIES: &str = "ecto-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `ecto-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_SCHEMAS, |database| database.read_schemas()),
        Stage::new(STAGE_MIGRATIONS, |database| database.apply_migrations()),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
    ])
}
