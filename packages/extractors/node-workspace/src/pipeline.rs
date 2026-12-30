//! Stages: the steps that turn a revision's Node workspace into the extraction. [`defaults`] is the
//! `workspace-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::{Dependencies, Options};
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

/// The workspace stage ([`STAGE_WORKSPACE`]): the workspace in `root` and its package manager, the one
/// `package_manager` names when it names one ([`Options`]).
pub fn workspace(root: String, package_manager: Option<String>) -> Stage {
    Stage::new(STAGE_WORKSPACE, move |dependencies| {
        dependencies.read_workspace(&root, package_manager.as_deref())
    })
}

/// The lockfile stage ([`STAGE_LOCKFILE`]): the lockfile the package manager reads.
pub fn lockfile() -> Stage {
    Stage::new(STAGE_LOCKFILE, |dependencies| dependencies.read_lockfile())
}

/// The graph stage ([`STAGE_GRAPH`]): the packages, what each declares and what the lockfile installs.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |dependencies| {
        let drawn = dependencies.entities.len();
        dependencies.draw()?;
        // What the lockfile says is drawn as it says it, never as a number.
        if let Some(entities) = dependencies.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The `workspace-dependencies` built-in: its stages, in order, the workspace stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        workspace(options.root.clone(), options.package_manager.clone()),
        lockfile(),
        graph(),
    ])
}
