//! Passes: the steps that turn a package's symbol graphs into the extraction. [`defaults`] is the `swift-public-api`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads or dumps the symbol graphs, and chooses the modules whose declarations are the API.
pub const PASS_GRAPHS: &str = "graphs";
/// Converts the modules' public symbols into declarations with their contract facts.
pub const PASS_DECLARATIONS: &str = "declarations";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `swift-public-api` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_GRAPHS, |database| database.read_graphs()),
        Pass::new(PASS_DECLARATIONS, |database| database.declare()),
    ])
}
