//! Stages: the steps that turn a revision's registered models into the extraction. [`defaults`] is the
//! `go-orm-schema` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::conventions::Rule;
use crate::{Database, Options};
use projections_extractor_sdk::pipeline;
use std::sync::Arc;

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

/// The files stage ([`STAGE_FILES`]): the Go sources `paths` selects (every application source by default) but those
/// `exclude` names, and the modules ([`Options`]).
pub fn files(paths: Option<Vec<String>>, exclude: Vec<String>) -> Stage {
    Stage::new(STAGE_FILES, move |database| database.read_files(paths.as_deref(), &exclude))
}

/// The models stage ([`STAGE_MODELS`]): each registered model, resolved, as a table.
pub fn models_stage() -> Stage {
    Stage::new(STAGE_MODELS, |database| database.resolve_models())
}

/// The conventions stage ([`STAGE_CONVENTIONS`]): the table naming rule `naming` ([`Options::naming`], read and
/// checked by [`crate::conventions::read`]), applied; nothing without one.
pub fn conventions(naming: Option<Arc<Rule>>) -> Stage {
    Stage::new(STAGE_CONVENTIONS, move |database| {
        crate::conventions::run(naming.as_deref(), database)
    })
}

/// The entities stage ([`STAGE_ENTITIES`]): each table, its columns, keys and indexes, and the foreign keys between
/// them, inferred ones only when `infer` ([`Options::infer_foreign_keys`]).
pub fn entities(infer: bool) -> Stage {
    Stage::new(STAGE_ENTITIES, move |database| database.draw(infer))
}

/// The `go-orm-schema` built-in: its stages, in order, given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.paths.clone(), options.exclude.clone()),
        models_stage(),
        conventions(options.naming.clone()),
        entities(options.infer_foreign_keys),
    ])
}
