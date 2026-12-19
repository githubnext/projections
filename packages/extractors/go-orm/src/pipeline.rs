//! Stages: the steps that turn a revision's registered models into the extraction. [`defaults`] is the
//! `go-orm-schema` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the Go sources and the modules `go.mod` files declare.
pub const STAGE_FILES: &str = "go-orm-schema/files";
/// Resolves the registered models into tables, named by their `TableName()` or their ORM's naming.
pub const STAGE_MODELS: &str = "go-orm-schema/models";
/// Applies the definition's conventions (`inputs.conventions`) to the models: nothing without them.
pub const STAGE_CONVENTIONS: &str = "go-orm-schema/conventions";
/// Draws each table, its columns, keys and indexes, and the foreign keys between them, as entities.
pub const STAGE_ENTITIES: &str = "go-orm-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `go-orm-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_MODELS, |database| database.resolve_models()),
        Stage::new(STAGE_CONVENTIONS, crate::conventions::run),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
    ])
}
