//! Stages: the steps that turn a revision's schema files into the extraction. [`defaults`] is the `rails-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Finds the schema files and the application's inflections, and reads them.
pub const STAGE_FILES: &str = "rails-schema/files";
/// Reads each schema file's declarations, `db/schema.rb`'s with the schema DSL.
pub const STAGE_SCHEMAS: &str = "rails-schema/schemas";
/// Draws each table and view, its columns, keys and indexes, the foreign keys between them and the enums, as entities.
pub const STAGE_ENTITIES: &str = "rails-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `rails-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_SCHEMAS, |database| database.read_schemas()),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
    ])
}
