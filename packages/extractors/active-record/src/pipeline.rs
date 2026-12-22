//! Stages: the steps that turn a revision's schema files into the extraction. [`defaults`] is the `rails-schema`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::{Database, Dsl, Options};
use projections_extractor_sdk::pipeline;

/// Finds the schema files and the application's inflections, and reads them.
pub const STAGE_FILES: &str = "rails-schema/files";
/// Reads each schema file's declarations, `db/schema.rb`'s with the schema DSL.
pub const STAGE_SCHEMAS: &str = "rails-schema/schemas";
/// Draws each table and view, its columns, keys and indexes, the foreign keys between them and the enums, as entities.
pub const STAGE_ENTITIES: &str = "rails-schema/entities";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The files stage ([`STAGE_FILES`]): the schema files `schemas` names, or the one application's own, and the
/// inflections `inflections` names, or its own ([`Options`]).
pub fn files(schemas: Option<Vec<String>>, inflections: Option<String>) -> Stage {
    Stage::new(STAGE_FILES, move |database| {
        database.read_files(schemas.as_deref(), inflections.as_deref())
    })
}

/// The schemas stage ([`STAGE_SCHEMAS`]): each schema file's declarations, `db/schema.rb`'s read with `dsl`: Active
/// Record's ([`Dsl::active_record`]), or that with a team's declarations defined.
pub fn schemas(dsl: Dsl) -> Stage {
    Stage::new(STAGE_SCHEMAS, move |database| database.read_schemas(&dsl))
}

/// The entities stage ([`STAGE_ENTITIES`]): each table and view, its columns, keys and indexes, the foreign keys
/// between them, and the enums.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |database| database.draw())
}

/// The `rails-schema` built-in: its stages, in order, the files stage given [`Options`] and the schemas stage Active
/// Record's DSL.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.schemas.clone(), options.inflections.clone()),
        schemas(Dsl::active_record()),
        entities(),
    ])
}
