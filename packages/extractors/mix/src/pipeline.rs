//! Stages: the steps that turn a Mix project's `mix.exs` files and `mix.lock` into the extraction. [`defaults`] is the
//! `mix-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named one, or
//! one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the projects: the root's `mix.exs` and, for an umbrella, each application's.
pub const STAGE_PROJECTS: &str = "mix-dependencies/projects";
/// Reads `mix.lock`.
pub const STAGE_LOCKFILE: &str = "mix-dependencies/lockfile";
/// Draws the projects, the packages and what depends on what.
pub const STAGE_GRAPH: &str = "mix-dependencies/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `mix-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PROJECTS, |database| database.read_projects()),
        Stage::new(STAGE_LOCKFILE, |database| database.read_lockfile()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
