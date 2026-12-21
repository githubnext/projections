//! Stages: the steps that turn a revision's SQL into the extraction. [`defaults`] is the `sql-schema` built-in; an
//! extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Apply, Database, Dialect, Layout, Options};
use projections_extractor_sdk::{Failed, Summaries, pipeline};

/// Finds the schema files and migrations and puts them in the order they run ([`Database::read_files`]).
pub const STAGE_FILES: &str = "sql-schema/files";
/// Chooses the dialect: the one given ([`Options::dialect`]), one a stage set, or the one the files' syntax shows
/// ([`Database::choose_dialect`]).
pub const STAGE_DIALECT: &str = "sql-schema/dialect";
/// Applies each file's statements in order with the apply stage's rules and handlers ([`apply_stage`], [`Database::apply`]).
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

/// The files stage ([`STAGE_FILES`]): the schema files and migrations `schema` and `migrations` name, or those
/// discovered, each group of migrations ordered by `layout` or the layout its files show ([`Options`]).
pub fn files(schema: Option<Vec<String>>, migrations: Option<Vec<String>>, layout: Option<Layout>) -> Stage {
    Stage::new(STAGE_FILES, move |database| {
        database.read_files(schema.as_deref(), migrations.as_deref(), layout)
    })
}

/// The dialect stage ([`STAGE_DIALECT`]): `dialect` ([`Options::dialect`]), else one already chosen, else the one the
/// files' syntax shows.
pub fn dialect_stage(dialect: Option<Dialect>) -> Stage {
    Stage::new(STAGE_DIALECT, move |database| database.choose_dialect(dialect))
}

/// The apply stage ([`STAGE_APPLY`]): each statement applied by `apply`'s handlers and rules ([`Apply`]: a team's, or
/// the default), without the tables `exclude` names as well ([`Options::exclude`], checked as `inputs.exclude` is
/// before anything is applied).
pub fn apply_stage(exclude: Vec<String>, apply: Apply) -> Stage {
    let Apply { rules, handlers } = apply;
    // A failure is the stage's, when it runs.
    let rules = crate::options::exclusions(&exclude)
        .map(|excluded| rules.excluding(excluded))
        .map_err(|error| Failed::summarized(&error, Summaries::Sdk));
    Stage::new(STAGE_APPLY, move |database| match &rules {
        Ok(rules) => database.apply(rules, &handlers),
        Err(failed) => Err(failed.clone().into()),
    })
}

/// The types stage ([`STAGE_TYPES`]): the columns of types nothing declares, besides those `types` names
/// ([`Options::types`], and any a team adds to them: `types_stage([options.types.clone(), ours].concat())`), each
/// checked as `inputs.types`' are.
pub fn types_stage(types: Vec<String>) -> Stage {
    Stage::new(STAGE_TYPES, move |database| database.check_types(&types))
}

/// The tables stage ([`STAGE_TABLES`]): the tables drawn.
pub fn tables() -> Stage {
    Stage::new(STAGE_TABLES, |database| database.draw())
}

/// The `sql-schema` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.schema.clone(), options.migrations.clone(), options.layout),
        dialect_stage(options.dialect),
        apply_stage(options.exclude.clone(), Apply::default()),
        types_stage(options.types.clone()),
        tables(),
    ])
}
