//! Stages: the steps that turn a revision's Prisma schema into the extraction. [`defaults`] is the `prisma-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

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

/// The `prisma-schema` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.read_files()),
        Stage::new(STAGE_PARSE, |database| database.parse()),
        Stage::new(STAGE_RESOLVE, |database| database.resolve()),
        Stage::new(STAGE_ENTITIES, |database| database.draw()),
        Stage::new(STAGE_CONVENTIONS, crate::conventions::run),
    ])
}
