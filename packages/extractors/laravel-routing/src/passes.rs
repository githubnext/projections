//! Passes: the steps that turn a revision's route files into the extraction. [`defaults`] is the `laravel-routes`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Routing;
use projections_extractor_sdk::passes;

/// Finds the applications with route files ([`Routing::roots`]).
pub const PASS_APPLICATIONS: &str = "applications";
/// Reads each application's registration and route files with the team's macros ([`Routing::macros`]).
pub const PASS_READ: &str = "read";
/// Draws each application's routes, middleware and unresolved declarations as entities.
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

/// The `laravel-routes` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_APPLICATIONS, |routing| routing.find_applications()),
        Pass::new(PASS_READ, |routing| routing.read()),
        Pass::new(PASS_ENTITIES, |routing| routing.draw()),
    ])
}
