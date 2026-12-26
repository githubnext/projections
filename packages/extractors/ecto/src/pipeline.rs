//! Stages: the steps that turn a revision's schema modules and migrations into the extraction. [`defaults`] is the
//! `ecto-schema` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::{Database, Dsl, Options};
use projections_extractor_sdk::pipeline;

/// Reads the sources that may declare or configure schemas.
pub const STAGE_FILES: &str = "ecto-schema/files";
/// Reads the schema modules the sources declare, their blocks with the schema DSL its stage is made with
/// ([`schemas_stage`]).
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

/// The files stage ([`STAGE_FILES`]): the sources `paths` selects ([`Options::paths`]; every `lib` directory's when it's
/// `None`) that may declare or configure schemas, parsed.
pub fn files(paths: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_FILES, move |database| database.read_files(paths.as_deref()))
}

/// The schemas stage ([`STAGE_SCHEMAS`]): the schema modules, read with `dsl`: Ecto's own ([`Dsl::ecto`]), or that with
/// a team's macros defined.
pub fn schemas_stage(dsl: Dsl) -> Stage {
    Stage::new(STAGE_SCHEMAS, move |database| database.read_schemas(&dsl))
}

/// The migrations stage ([`STAGE_MIGRATIONS`]): the migrations in `directories` ([`Options::migrations`]), applied.
pub fn migrations(directories: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_MIGRATIONS, move |database| database.apply_migrations(directories.as_deref()))
}

/// The entities stage ([`STAGE_ENTITIES`]): the tables, columns, keys and associations.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |database| database.draw())
}

/// The `ecto-schema` built-in: its stages, in order, the files and migrations stages each given their part of
/// [`Options`] and the schemas stage Ecto's DSL.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.paths.clone()),
        schemas_stage(Dsl::ecto()),
        migrations(options.migrations.clone()),
        entities(),
    ])
}
