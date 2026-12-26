//! Stages: the steps that turn a revision's routes files into the extraction. [`defaults`] is the `rails-routes`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::Dsl;
use crate::extract::Routing;
use crate::options::Options;
use projections_extractor_sdk::pipeline;

/// Finds each application's routes file and reads it, its inflections and whether it is API-only ([`files`]).
pub const STAGE_FILES: &str = "rails-routes/files";
/// Evaluates each routes file with the routing DSL ([`evaluate_stage`]).
pub const STAGE_EVALUATE: &str = "rails-routes/evaluate";
/// Draws each application's constrained scopes, routes and unresolved declarations as entities ([`entities_stage`]).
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

/// The files stage ([`STAGE_FILES`]): each application's routes file (those `routes` selects, or every application's),
/// its inflections (from the initializer `inflections`, or the one beside it) and whether it is API-only
/// ([`Options::routes`], [`Options::inflections`]).
pub fn files(routes: Option<Vec<String>>, inflections: Option<String>) -> Stage {
    Stage::new(STAGE_FILES, move |routing| {
        routing.read_files(routes.as_deref(), inflections.as_deref())
    })
}

/// The evaluate stage ([`STAGE_EVALUATE`]): each routes file evaluated with the routing `dsl` (Rails' own,
/// [`Dsl::rails`], or a team's with helpers of its own).
pub fn evaluate_stage(dsl: Dsl) -> Stage {
    Stage::new(STAGE_EVALUATE, move |routing| routing.evaluate(&dsl))
}

/// The entities stage ([`STAGE_ENTITIES`]): each application's constrained scopes, routes and unresolved declarations.
pub fn entities_stage() -> Stage {
    Stage::new(STAGE_ENTITIES, |routing| routing.draw())
}

/// The `rails-routes` built-in: its stages, in order, the files stage given [`Options`] and the evaluate stage Rails' own
/// DSL.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.routes.clone(), options.inflections.clone()),
        evaluate_stage(Dsl::rails()),
        entities_stage(),
    ])
}
