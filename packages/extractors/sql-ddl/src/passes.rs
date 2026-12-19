//! Passes: the steps that turn a revision's SQL into the extraction. [`defaults`] is the `sql-schema` built-in; an
//! extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds the schema files and migrations and puts them in the order they run ([`Database::read_files`]).
pub const PASS_FILES: &str = "files";
/// Chooses the dialect: `inputs.dialect`, one a pass set, or the one the files' syntax shows ([`Database::choose_dialect`]).
pub const PASS_DIALECT: &str = "dialect";
/// Applies each file's statements in order with [`Database::rules`] and [`Database::handlers`] ([`Database::apply`]).
pub const PASS_APPLY: &str = "apply";
/// Draws the tables, views and enums applied as entities and relationships ([`Database::draw`]).
pub const PASS_TABLES: &str = "tables";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `sql-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_DIALECT, |database| database.choose_dialect()),
        Pass::new(PASS_APPLY, |database| database.apply()),
        Pass::new(PASS_TABLES, |database| database.draw()),
    ])
}
