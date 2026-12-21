//! Stages: the steps that turn a revision's JPA mappings into the extraction. [`defaults`] is the `jpa-schema`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Database, Naming, Options};
use projections_extractor_sdk::pipeline;

/// Reads and parses the selected Java and Kotlin sources ([`files`]).
pub const STAGE_FILES: &str = "jpa-schema/files";
/// Maps the sources' JPA annotations to tables, columns, keys and enums, with the naming strategy's physical names
/// ([`schema_stage`]).
pub const STAGE_SCHEMA: &str = "jpa-schema/schema";
/// Draws each table, its columns, keys and indexes, the foreign keys between them and the enums, as entities
/// ([`entities_stage`]).
pub const STAGE_ENTITIES: &str = "jpa-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The files stage ([`STAGE_FILES`]): the Java and Kotlin sources the selections `sources` name (every one outside
/// test sources without them) but those the globs `exclude` match ([`Options::sources`], [`Options::exclude`], checked
/// as their inputs are), read and parsed.
pub fn files(sources: Option<Vec<String>>, exclude: Vec<String>) -> Stage {
    Stage::new(STAGE_FILES, move |database| database.read_files(sources.as_deref(), &exclude))
}

/// The schema stage ([`STAGE_SCHEMA`]): the sources' JPA mappings as tables, with physical names by `naming`
/// ([`Options::naming`], or a team's own strategy).
pub fn schema_stage(naming: Naming) -> Stage {
    Stage::new(STAGE_SCHEMA, move |database| database.map(&naming))
}

/// The entities stage ([`STAGE_ENTITIES`]): each table, its columns, keys and indexes, the foreign keys between them
/// and the enums columns store.
pub fn entities_stage() -> Stage {
    Stage::new(STAGE_ENTITIES, |database| database.draw())
}

/// The `jpa-schema` built-in: its stages, in order, the files and schema stages given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.sources.clone(), options.exclude.clone()),
        schema_stage(options.naming.clone()),
        entities_stage(),
    ])
}
