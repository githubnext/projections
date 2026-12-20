//! Stages: the steps that turn a revision's data tables into the extraction. [`defaults`] is the
//! `openrewrite-data-tables` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Finds the data tables (`inputs.tables`, or the latest run's) and reads the ones the built-in knows.
pub const STAGE_TABLES: &str = "openrewrite-data-tables/tables";
/// Draws each source file's uses of packages (or types), inside its build module.
pub const STAGE_USES: &str = "openrewrite-data-tables/uses";
/// Draws each build project's dependencies, inside its module.
pub const STAGE_DEPENDENCIES: &str = "openrewrite-data-tables/dependencies";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `openrewrite-data-tables` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_TABLES, |database| database.read_tables()),
        Stage::new(STAGE_USES, |database| database.draw_uses()),
        Stage::new(STAGE_DEPENDENCIES, |database| database.draw_dependencies()),
    ])
}
