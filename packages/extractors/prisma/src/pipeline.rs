//! Stages: the steps that turn a revision's Prisma schema into the extraction. [`defaults`] is the `prisma-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::conventions::Field;
use crate::{Database, Options};
use projections_extractor_sdk::pipeline;
use std::sync::Arc;

/// Finds the schema files and reads them.
pub const STAGE_FILES: &str = "prisma-schema/files";
/// Parses each schema file into its blocks, with their documentation comments.
pub const STAGE_PARSE: &str = "prisma-schema/parse";
/// Resolves the files' blocks into one validated data model.
pub const STAGE_RESOLVE: &str = "prisma-schema/resolve";
/// Draws each table and view, its columns, keys and indexes, the relations between them and the enums, as entities.
pub const STAGE_ENTITIES: &str = "prisma-schema/entities";
/// Draws the definition's conventions (`inputs.conventions`) on the entities: nothing without them.
pub const STAGE_CONVENTIONS: &str = "prisma-schema/conventions";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The files stage ([`STAGE_FILES`]): the schema files and folders `schemas` names, or every `.prisma` file
/// ([`Options::schemas`]).
pub fn files(schemas: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_FILES, move |database| database.read_files(schemas.as_deref()))
}

/// The parse stage ([`STAGE_PARSE`]): each schema file's blocks, with their documentation comments.
pub fn parse_stage() -> Stage {
    Stage::new(STAGE_PARSE, |database| database.parse())
}

/// The resolve stage ([`STAGE_RESOLVE`]): the files' blocks as one validated data model.
pub fn resolve_stage() -> Stage {
    Stage::new(STAGE_RESOLVE, |database| database.resolve())
}

/// The entities stage ([`STAGE_ENTITIES`]): each table and view, its columns, keys and indexes, the relations between
/// them and the enums.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |database| database.draw())
}

/// The conventions stage ([`STAGE_CONVENTIONS`]): the field conventions `fields` ([`Options::conventions`], read and
/// checked by [`crate::conventions::read`] or made by [`Field::tag`] and [`Field::hook`]), each drawn on the entities.
pub fn conventions(fields: Arc<[Field]>) -> Stage {
    Stage::new(STAGE_CONVENTIONS, move |database| crate::conventions::run(&fields, database))
}

/// The `prisma-schema` built-in: its stages, in order, the files and conventions stages given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.schemas.clone()),
        parse_stage(),
        resolve_stage(),
        entities(),
        conventions(options.conventions.clone()),
    ])
}
