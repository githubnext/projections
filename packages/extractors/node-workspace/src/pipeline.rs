//! Stages: the steps that turn a revision's Node workspace into the extraction. [`defaults`] is the
//! `workspace-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Dependencies;
use projections_extractor_sdk::pipeline;

/// Reads the root manifest, finds the package manager and the lockfile it reads, and reads the workspace's packages.
pub const STAGE_WORKSPACE: &str = "workspace-dependencies/workspace";
/// Parses the lockfile.
pub const STAGE_LOCKFILE: &str = "workspace-dependencies/lockfile";
/// Draws the packages, what each declares and what the lockfile installs.
pub const STAGE_GRAPH: &str = "workspace-dependencies/graph";

/// The family of [`Dependencies`] states, whatever context they borrow.
pub enum DependenciesFamily {}

impl pipeline::State for DependenciesFamily {
    type At<'c> = Dependencies<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<DependenciesFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<DependenciesFamily>;

/// The `workspace-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_WORKSPACE, |dependencies| dependencies.read_workspace()),
        Stage::new(STAGE_LOCKFILE, |dependencies| dependencies.read_lockfile()),
        Stage::new(STAGE_GRAPH, |dependencies| dependencies.draw()),
    ])
}
