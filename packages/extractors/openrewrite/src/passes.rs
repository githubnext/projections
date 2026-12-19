//! Passes: the steps that turn a revision's data tables into the extraction. [`defaults`] is the
//! `openrewrite-data-tables` built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds the data tables (`inputs.tables`, or the latest run's) and reads the ones the built-in knows.
pub const PASS_TABLES: &str = "tables";
/// Draws each source file's uses of packages (or types), inside its build module.
pub const PASS_USES: &str = "uses";
/// Draws each build project's dependencies, inside its module.
pub const PASS_DEPENDENCIES: &str = "dependencies";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `openrewrite-data-tables` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_TABLES, |database| database.read_tables()),
        Pass::new(PASS_USES, |database| database.draw_uses()),
        Pass::new(PASS_DEPENDENCIES, |database| database.draw_dependencies()),
    ])
}
