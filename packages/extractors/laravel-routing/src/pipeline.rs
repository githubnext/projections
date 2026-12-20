//! Stages: the steps that turn a revision's route files into the extraction. [`defaults`] is the `laravel-routes`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Routing;
use projections_extractor_sdk::pipeline;

/// Finds the applications with route files ([`Routing::roots`]).
pub const STAGE_APPLICATIONS: &str = "laravel-routes/applications";
/// Reads each application's registration and route files with the team's macros ([`Routing::macros`]).
pub const STAGE_READ: &str = "laravel-routes/read";
/// Draws each application's routes, middleware and unresolved declarations as entities.
pub const STAGE_ENTITIES: &str = "laravel-routes/entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl pipeline::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Routings>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Routings>;

/// The `laravel-routes` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_APPLICATIONS, |routing| routing.find_applications()),
        Stage::new(STAGE_READ, |routing| routing.read()),
        Stage::new(STAGE_ENTITIES, |routing| routing.draw()),
    ])
}
