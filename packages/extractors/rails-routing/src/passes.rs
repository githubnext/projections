//! Passes: the steps that turn a revision's routes files into the extraction. [`defaults`] is the `rails-routes`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::extract::Routing;
use projections_extractor_sdk::passes;

/// Finds each application's routes file and reads it, its inflections and whether it is API-only.
pub const PASS_FILES: &str = "files";
/// Evaluates each routes file with the routing DSL ([`Routing::dsl`]).
pub const PASS_EVALUATE: &str = "evaluate";
/// Draws each application's constrained scopes, routes and unresolved declarations as entities.
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl passes::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Routings>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Routings>;

/// The `rails-routes` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |routing| routing.read_files()),
        Pass::new(PASS_EVALUATE, |routing| routing.evaluate()),
        Pass::new(PASS_ENTITIES, |routing| routing.draw()),
    ])
}
