//! Stages: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `laravel-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Schema;
use projections_extractor_sdk::pipeline;

/// Reads each application's schema dump and migrations ([`Schema::applications`]).
pub const STAGE_FILES: &str = "laravel-schema/files";
/// Applies each application's dump and migrations with the team's macros ([`Schema::macros`]).
pub const STAGE_APPLY: &str = "laravel-schema/apply";
/// Draws each application's tables, columns, indexes and foreign keys as entities and relationships.
pub const STAGE_TABLES: &str = "laravel-schema/tables";

/// The family of [`Schema`]s, whatever context they borrow.
pub enum Schemas {}

impl pipeline::State for Schemas {
    type At<'c> = Schema<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Schemas>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Schemas>;

/// The `laravel-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |schema| schema.read_files()),
        Stage::new(STAGE_APPLY, |schema| schema.apply()),
        Stage::new(STAGE_TABLES, |schema| schema.draw()),
    ])
}
