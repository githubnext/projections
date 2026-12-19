//! Passes: the steps that turn a revision's `Gemfile.lock` (or a gem's gemspec) into the extraction. [`defaults`] is the
//! `bundler-dependencies` built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Chooses what the extraction reads: the lockfile, or the gemspec of a gem that tracks none.
pub const PASS_FILES: &str = "files";
/// Reads the lockfile or the gemspec [`PASS_FILES`] chose.
pub const PASS_READ: &str = "read";
/// Draws the project, its gems and what depends on what.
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

/// The `bundler-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.find_files()),
        Pass::new(PASS_READ, |database| database.read()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
