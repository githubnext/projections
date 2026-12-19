//! Passes: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `django-migrations`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the options, finds the apps and reads their migration modules.
pub const PASS_FILES: &str = "files";
/// Parses the migrations and orders them by their dependencies.
pub const PASS_MIGRATIONS: &str = "migrations";
/// Replays the migrations' operations into the state they build.
pub const PASS_STATE: &str = "state";
/// Draws each table, its columns, keys, indexes and constraints, and the keys between them, as entities.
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

/// The `django-migrations` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_MIGRATIONS, |database| database.read_migrations()),
        Pass::new(PASS_STATE, |database| database.replay()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
    ])
}
