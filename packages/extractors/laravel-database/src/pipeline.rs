//! Stages: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `laravel-schema`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Macros, Options, Schema};
use projections_extractor_sdk::pipeline;

/// Reads each application's schema dump and migrations ([`files`], [`Schema::applications`]).
pub const STAGE_FILES: &str = "laravel-schema/files";
/// Applies each application's dump and migrations with the team's macros ([`apply_stage`]).
pub const STAGE_APPLY: &str = "laravel-schema/apply";
/// Draws each application's tables, columns, indexes and foreign keys as entities and relationships ([`tables`]).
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

/// The files stage ([`STAGE_FILES`]): the `application` directory, or each Laravel application found, with its schema
/// dump (`dump`, or the one in `database/schema`) and migrations (and those in the directories `paths`)
/// ([`Options::application`], [`Options::paths`], [`Options::dump`], checked as their inputs are).
pub fn files(application: Option<String>, paths: Vec<String>, dump: Option<String>) -> Stage {
    Stage::new(STAGE_FILES, move |schema| {
        schema.read_files(application.as_deref(), &paths, dump.as_deref())
    })
}

/// The apply stage ([`STAGE_APPLY`]): each application's dump and migrations applied, with the team's `macros` (none in
/// the built-in).
pub fn apply_stage(macros: Macros) -> Stage {
    Stage::new(STAGE_APPLY, move |schema| schema.apply(&macros))
}

/// The tables stage ([`STAGE_TABLES`]): each application's tables, columns, indexes and foreign keys as entities and
/// relationships.
pub fn tables() -> Stage {
    Stage::new(STAGE_TABLES, |schema| schema.draw())
}

/// The `laravel-schema` built-in: its stages, in order, the files stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.application.clone(), options.paths.clone(), options.dump.clone()),
        apply_stage(Macros::default()),
        tables(),
    ])
}
