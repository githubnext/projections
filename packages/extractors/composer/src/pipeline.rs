//! Stages: the steps that turn a revision's `composer.json` and `composer.lock` files into the extraction. [`defaults`]
//! is the `composer-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Database, Options};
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

/// The projects stage ([`STAGE_PROJECTS`]): the manifests under `root` but those `exclude` matches ([`Options`]).
pub fn projects(root: String, exclude: Vec<String>) -> Stage {
    Stage::new(STAGE_PROJECTS, move |database| database.read_projects(&root, &exclude))
}

/// The lockfiles stage ([`STAGE_LOCKFILES`]): each project's `composer.lock`.
pub fn lockfiles() -> Stage {
    Stage::new(STAGE_LOCKFILES, |database| database.read_lockfiles())
}

/// The graph stage ([`STAGE_GRAPH`]): every requirement resolved, and the projects, packages and dependencies drawn.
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

/// The `composer-dependencies` built-in: its stages, in order, the projects stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        projects(options.root.clone(), options.exclude.clone()),
        lockfiles(),
        graph_stage(),
    ])
}
