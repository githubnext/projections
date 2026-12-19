//! Passes: the steps that turn a revision's registered models into the extraction. [`defaults`] is the
//! `go-orm-schema` built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the Go sources and the modules `go.mod` files declare.
pub const PASS_FILES: &str = "files";
/// Resolves the registered models into tables, named by their `TableName()` or their ORM's naming.
pub const PASS_MODELS: &str = "models";
/// Applies the definition's conventions (`inputs.conventions`) to the models: nothing without them.
pub const PASS_CONVENTIONS: &str = "conventions";
/// Draws each table, its columns, keys and indexes, and the foreign keys between them, as entities.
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

/// The `go-orm-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_MODELS, |database| database.resolve_models()),
        Pass::new(PASS_CONVENTIONS, crate::conventions::run),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
    ])
}
