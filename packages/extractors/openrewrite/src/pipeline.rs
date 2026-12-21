//! Stages: the steps that turn a revision's data tables into the extraction. [`defaults`] is the
//! `openrewrite-data-tables` built-in, made from the factories here; an extension is the defaults with stages of its own
//! put before or after a named one, or one replaced.

use crate::{Database, Detail, Options};
use projections_extractor_sdk::pipeline;
use std::collections::BTreeMap;

/// Finds the data tables (`inputs.tables`, or the latest run's) and reads the ones the built-in knows ([`tables`]).
pub const STAGE_TABLES: &str = "openrewrite-data-tables/tables";
/// Draws each source file's uses of packages (or types), inside its build module ([`uses_stage`]).
pub const STAGE_USES: &str = "openrewrite-data-tables/uses";
/// Draws each build project's dependencies, inside its module ([`dependencies_stage`]).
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

/// The tables stage ([`STAGE_TABLES`]): the tables `declared` names ([`Options::tables`]), or the latest run's, read,
/// the tables' source paths read from `root` ([`Options::root`]), each checked as its input is.
pub fn tables(declared: Option<Vec<String>>, root: Option<String>) -> Stage {
    Stage::new(STAGE_TABLES, move |database| {
        database.read_tables(declared.as_deref(), root.as_deref())
    })
}

/// The uses stage ([`STAGE_USES`]): each source file's uses of packages (or types, by `detail`), but for packages the
/// prefixes `packages` don't keep, the tables' source paths read from `root` ([`Options::detail`],
/// [`Options::packages`], [`Options::root`]).
pub fn uses_stage(detail: Detail, packages: Vec<String>, root: Option<String>) -> Stage {
    Stage::new(STAGE_USES, move |database| database.draw_uses(detail, &packages, root.as_deref()))
}

/// The dependencies stage ([`STAGE_DEPENDENCIES`]): each build project's dependencies, inside its module or the one
/// `projects` maps its name to ([`Options::projects`]).
pub fn dependencies_stage(projects: BTreeMap<String, String>) -> Stage {
    Stage::new(STAGE_DEPENDENCIES, move |database| database.draw_dependencies(&projects))
}

/// The `openrewrite-data-tables` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        tables(options.tables.clone(), options.root.clone()),
        uses_stage(options.detail, options.packages.clone(), options.root.clone()),
        dependencies_stage(options.projects.clone()),
    ])
}
