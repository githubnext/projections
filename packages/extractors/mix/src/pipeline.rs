//! Stages: the steps that turn a Mix project's `mix.exs` files and `mix.lock` into the extraction. [`defaults`] is the
//! `mix-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named one, or
//! one replaced.

use crate::{Database, Options};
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

/// The projects stage ([`STAGE_PROJECTS`]): the `mix.exs` in `root` ([`Options::root`]) and an umbrella's applications.
pub fn projects(root: String) -> Stage {
    Stage::new(STAGE_PROJECTS, move |database| database.read_projects(&root))
}

/// The lockfile stage ([`STAGE_LOCKFILE`]): `mix.lock`.
pub fn lockfile() -> Stage {
    Stage::new(STAGE_LOCKFILE, |database| database.read_lockfile())
}

/// The graph stage ([`STAGE_GRAPH`]): the projects, the packages and what depends on what.
pub fn graph_stage() -> Stage {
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

/// The `mix-dependencies` built-in: its stages, in order, the projects stage given [`Options::root`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![projects(options.root.clone()), lockfile(), graph_stage()])
}
