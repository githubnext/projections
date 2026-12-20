//! Stages: the steps that turn a revision's JPA mappings into the extraction. [`defaults`] is the `jpa-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Selects the naming `inputs.naming` names, and reads and parses the selected Java and Kotlin sources.
pub const STAGE_FILES: &str = "jpa-schema/files";
/// Maps the sources' JPA annotations to tables, columns, keys and enums, with the naming strategy's physical names.
pub const STAGE_SCHEMA: &str = "jpa-schema/schema";
/// Draws each table, its columns, keys and indexes, the foreign keys between them and the enums, as entities.
pub const STAGE_ENTITIES: &str = "jpa-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `jpa-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_SCHEMA, |database| database.map()),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
    ])
}
