//! Stages: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `django-migrations`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Backend, Database, Operations, Options, Swappable};
use projections_extractor_sdk::pipeline;
use std::collections::BTreeMap;

/// Finds the apps and reads their migration modules ([`files`]).
pub const STAGE_FILES: &str = "django-migrations/files";
/// Parses the migrations and orders them by their dependencies ([`migrations_stage`]).
pub const STAGE_MIGRATIONS: &str = "django-migrations/migrations";
/// Replays the migrations' operations into the state they build ([`state_stage`]).
pub const STAGE_STATE: &str = "django-migrations/state";
/// Draws each table, its columns, keys, indexes and constraints, and the keys between them, as entities ([`entities`]).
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

/// The files stage ([`STAGE_FILES`]): the apps the globs `apps` select but those `exclude` leaves out
/// ([`Options::apps`], [`Options::exclude`]), each with its migration modules.
pub fn files(apps: Option<Vec<String>>, exclude: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_FILES, move |database| {
        database.read_files(apps.as_deref(), exclude.as_deref())
    })
}

/// The migrations stage ([`STAGE_MIGRATIONS`]): the migrations parsed and ordered, a swappable setting's model by
/// `swappable` ([`Options::swappable`]).
pub fn migrations_stage(swappable: Swappable) -> Stage {
    Stage::new(STAGE_MIGRATIONS, move |database| database.read_migrations(&swappable))
}

/// The state stage ([`STAGE_STATE`]): the migrations' operations replayed with `operations` (Django's,
/// [`Operations::django`], or a team's), a swappable setting's model by `swappable` ([`Options::swappable`]).
pub fn state_stage(swappable: Swappable, operations: Operations) -> Stage {
    Stage::new(STAGE_STATE, move |database| database.replay(&swappable, &operations))
}

/// The entities stage ([`STAGE_ENTITIES`]): the tables drawn with `backend`'s column types, a swappable setting's model
/// by `swappable`, and the Django field class each custom field class in `fields` stands for ([`Options::backend`],
/// [`Options::swappable`], [`Options::fields`]).
pub fn entities(backend: Backend, swappable: Swappable, fields: BTreeMap<String, String>) -> Stage {
    Stage::new(STAGE_ENTITIES, move |database| database.draw(backend, &swappable, &fields))
}

/// The `django-migrations` built-in: its stages, in order, each given its part of [`Options`], the state stage Django's
/// operations.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.apps.clone(), options.exclude.clone()),
        migrations_stage(options.swappable.clone()),
        state_stage(options.swappable.clone(), Operations::django()),
        entities(options.backend, options.swappable.clone(), options.fields.clone()),
    ])
}
