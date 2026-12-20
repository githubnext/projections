//! Stages: the steps that turn a revision's routes files into the extraction. [`defaults`] is the `rails-routes`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::extract::Routing;
use projections_extractor_sdk::pipeline;

/// Finds each application's routes file and reads it, its inflections and whether it is API-only.
pub const STAGE_FILES: &str = "rails-routes/files";
/// Evaluates each routes file with the routing DSL ([`Routing::dsl`]).
pub const STAGE_EVALUATE: &str = "rails-routes/evaluate";
/// Draws each application's constrained scopes, routes and unresolved declarations as entities.
pub const STAGE_ENTITIES: &str = "rails-routes/entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl pipeline::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Routings>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Routings>;

/// The `rails-routes` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |routing| routing.read_files()),
        Stage::new(STAGE_EVALUATE, |routing| routing.evaluate()),
        Stage::new(STAGE_ENTITIES, |routing| routing.draw()),
    ])
}
