//! Passes: the steps that turn a revision's Node workspace into the extraction. [`defaults`] is the
//! `workspace-dependencies` built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Dependencies;
use projections_extractor_sdk::passes;

/// Reads the root manifest, finds the package manager and the lockfile it reads, and reads the workspace's packages.
pub const PASS_WORKSPACE: &str = "workspace";
/// Parses the lockfile.
pub const PASS_LOCKFILE: &str = "lockfile";
/// Draws the packages, what each declares and what the lockfile installs.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Dependencies`] states, whatever context they borrow.
pub enum DependenciesFamily {}

impl passes::State for DependenciesFamily {
    type At<'c> = Dependencies<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<DependenciesFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<DependenciesFamily>;

/// The `workspace-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_WORKSPACE, |dependencies| dependencies.read_workspace()),
        Pass::new(PASS_LOCKFILE, |dependencies| dependencies.read_lockfile()),
        Pass::new(PASS_GRAPH, |dependencies| dependencies.draw()),
    ])
}
