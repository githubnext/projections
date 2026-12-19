//! Passes: the steps that turn a revision's `composer.json` and `composer.lock` files into the extraction. [`defaults`]
//! is the `composer-dependencies` built-in; an extension is the defaults with passes of its own put before or after a
//! named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds and reads the projects: every `composer.json` under `inputs.root` that isn't excluded or installed.
pub const PASS_PROJECTS: &str = "projects";
/// Reads the `composer.lock` beside each project.
pub const PASS_LOCKFILES: &str = "lockfiles";
/// Resolves each requirement and draws the projects, the packages and what depends on what.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `composer-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_PROJECTS, |database| database.read_projects()),
        Pass::new(PASS_LOCKFILES, |database| database.read_lockfiles()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
