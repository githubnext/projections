//! Passes: the steps that turn a Python project's `pyproject.toml` files and lockfile into the extraction. [`defaults`]
//! is the `python-dependencies` built-in; an extension is the defaults with passes of its own put before or after a
//! named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the projects: the root's `pyproject.toml` and a uv workspace's members, and chooses the manager.
pub const PASS_PROJECTS: &str = "projects";
/// Reads the manager's lockfile, or the requirements files, and applies what it records the projects declaring.
pub const PASS_LOCKFILE: &str = "lockfile";
/// Draws the projects, the packages and what depends on what.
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

/// The `python-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_PROJECTS, |database| database.read_projects()),
        Pass::new(PASS_LOCKFILE, |database| database.read_lockfile()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
