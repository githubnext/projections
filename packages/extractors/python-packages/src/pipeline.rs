//! Stages: the steps that turn a Python project's `pyproject.toml` files and lockfile into the extraction. [`defaults`]
//! is the `python-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Database, Manager, Options};
use projections_extractor_sdk::pipeline;

/// Reads the projects: the root's `pyproject.toml` and a uv workspace's members, and chooses the manager.
pub const STAGE_PROJECTS: &str = "python-dependencies/projects";
/// Reads the manager's lockfile, or the requirements files, and applies what it records the projects declaring.
pub const STAGE_LOCKFILE: &str = "python-dependencies/lockfile";
/// Draws the projects, the packages and what depends on what.
pub const STAGE_GRAPH: &str = "python-dependencies/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The projects stage ([`STAGE_PROJECTS`]): the projects in `root`, the manager `manager` names (else the one their
/// files show), and the requirements files `requirements` names (else the root's) ([`Options`]).
pub fn projects_stage(root: String, manager: Option<Manager>, requirements: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_PROJECTS, move |database| {
        database.read_projects(&root, manager, requirements.as_deref())
    })
}

/// The lockfile stage ([`STAGE_LOCKFILE`]): the manager's lockfile, or the requirements files, applied to the projects.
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

/// The `python-dependencies` built-in: its stages, in order, the projects stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        projects_stage(options.root.clone(), options.manager, options.requirements.clone()),
        lockfile(),
        graph_stage(),
    ])
}
