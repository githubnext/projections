//! Stages: the steps that turn a revision's `Gemfile.lock` (or a gem's gemspec) into the extraction. [`defaults`] is the
//! `bundler-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Chooses what the extraction reads: the lockfile, or the gemspec of a gem that tracks none.
pub const STAGE_FILES: &str = "bundler-dependencies/files";
/// Reads the lockfile or the gemspec [`STAGE_FILES`] chose.
pub const STAGE_READ: &str = "bundler-dependencies/read";
/// Draws the project, its gems and what depends on what.
pub const STAGE_GRAPH: &str = "bundler-dependencies/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `bundler-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.find_files()),
        Stage::new(STAGE_READ, |database| database.read()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
