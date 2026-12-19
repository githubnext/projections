//! Passes: the steps that turn the server a definition names into the extraction. [`defaults`] is the
//! `mcp-server` built-in; an extension is the defaults with passes of its own put before or after a named one, or
//! one replaced.

use crate::Results;
use projections_extractor_sdk::passes;

/// Reads how the definition starts the server ([`Results::launch`]).
pub const PASS_LAUNCH: &str = "launch";
/// Starts the server, once trusted, and lists its surface over stdio ([`Results::surface`]).
pub const PASS_LIST: &str = "list";
/// Draws a declaration for each tool, resource, resource template and prompt ([`Results::entities`]).
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Results`], whatever context they borrow.
pub enum Servers {}

impl passes::State for Servers {
    type At<'c> = Results<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Servers>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Servers>;

/// The `mcp-server` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_LAUNCH, |results| results.read_launch()),
        Pass::new(PASS_LIST, |results| results.list()),
        Pass::new(PASS_ENTITIES, |results| results.draw()),
    ])
}
