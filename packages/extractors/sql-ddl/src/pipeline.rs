//! Stages: the steps that turn a revision's SQL into the extraction. [`defaults`] is the `sql-schema` built-in; an
//! extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Finds the schema files and migrations and puts them in the order they run ([`Database::read_files`]).
pub const STAGE_FILES: &str = "sql-schema/files";
/// Chooses the dialect: `inputs.dialect`, one a stage set, or the one the files' syntax shows ([`Database::choose_dialect`]).
pub const STAGE_DIALECT: &str = "sql-schema/dialect";
/// Applies each file's statements in order with [`Database::rules`] and [`Database::handlers`] ([`Database::apply`]).
pub const STAGE_APPLY: &str = "sql-schema/apply";
/// Reports the columns whose type the dialect doesn't have and no statement declares ([`Database::check_types`]).
pub const STAGE_TYPES: &str = "sql-schema/types";
/// Draws the tables, views and enums applied as entities and relationships ([`Database::draw`]).
pub const STAGE_TABLES: &str = "sql-schema/tables";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `sql-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_DIALECT, |database| database.choose_dialect()),
        Stage::new(STAGE_APPLY, |database| database.apply()),
        Stage::new(STAGE_TYPES, |database| database.check_types()),
        Stage::new(STAGE_TABLES, |database| database.draw()),
    ])
}
