//! Stages: the steps that turn a revision's `composer.json` and `composer.lock` files into the extraction. [`defaults`]
//! is the `composer-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Finds and reads the projects: every `composer.json` under `inputs.root` that isn't excluded or installed.
pub const STAGE_PROJECTS: &str = "composer-dependencies/projects";
/// Reads the `composer.lock` beside each project.
pub const STAGE_LOCKFILES: &str = "composer-dependencies/lockfiles";
/// Resolves each requirement and draws the projects, the packages and what depends on what.
pub const STAGE_GRAPH: &str = "composer-dependencies/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `composer-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PROJECTS, |database| database.read_projects()),
        Stage::new(STAGE_LOCKFILES, |database| database.read_lockfiles()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
