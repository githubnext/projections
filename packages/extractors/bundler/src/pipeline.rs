//! Stages: the steps that turn a revision's `Gemfile.lock` (or a gem's gemspec) into the extraction. [`defaults`] is the
//! `bundler-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::{Database, Options};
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

/// The files stage ([`STAGE_FILES`]): the lockfile `lockfile` names, else the one beside `gemspec` or at the root, or
/// the gemspec of a gem that tracks none ([`Options`]).
pub fn files(gemspec: Option<String>, lockfile: Option<String>) -> Stage {
    Stage::new(STAGE_FILES, move |database| {
        database.find_files(gemspec.as_deref(), lockfile.as_deref())
    })
}

/// The read stage ([`STAGE_READ`]): the lockfile or gemspec the files stage chose.
pub fn read() -> Stage {
    Stage::new(STAGE_READ, |database| database.read())
}

/// The graph stage ([`STAGE_GRAPH`]): the project, its gems and what depends on what.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |database| {
        let drawn = database.entities.len();
        database.draw()?;
        // What the lockfile says is drawn as it says it, never as a number.
        if let Some(entities) = database.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The `bundler-dependencies` built-in: its stages, in order, the files stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![files(options.gemspec.clone(), options.lockfile.clone()), read(), graph()])
}
