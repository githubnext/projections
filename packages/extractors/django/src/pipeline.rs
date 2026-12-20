//! Stages: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `django-migrations`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the options, finds the apps and reads their migration modules.
pub const STAGE_FILES: &str = "django-migrations/files";
/// Parses the migrations and orders them by their dependencies.
pub const STAGE_MIGRATIONS: &str = "django-migrations/migrations";
/// Replays the migrations' operations into the state they build.
pub const STAGE_STATE: &str = "django-migrations/state";
/// Draws each table, its columns, keys, indexes and constraints, and the keys between them, as entities.
pub const STAGE_ENTITIES: &str = "django-migrations/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `django-migrations` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_MIGRATIONS, |database| database.read_migrations()),
        Stage::new(STAGE_STATE, |database| database.replay()),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
    ])
}
