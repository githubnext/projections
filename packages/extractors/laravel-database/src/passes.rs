//! Passes: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `laravel-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Schema;
use projections_extractor_sdk::passes;

/// Reads each application's schema dump and migrations ([`Schema::applications`]).
pub const PASS_FILES: &str = "files";
/// Applies each application's dump and migrations with the team's macros ([`Schema::macros`]).
pub const PASS_APPLY: &str = "apply";
/// Draws each application's tables, columns, indexes and foreign keys as entities and relationships.
pub const PASS_TABLES: &str = "tables";

/// The family of [`Schema`]s, whatever context they borrow.
pub enum Schemas {}

impl passes::State for Schemas {
    type At<'c> = Schema<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Schemas>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Schemas>;

/// The `laravel-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |schema| schema.read_files()),
        Pass::new(PASS_APPLY, |schema| schema.apply()),
        Pass::new(PASS_TABLES, |schema| schema.draw()),
    ])
}
