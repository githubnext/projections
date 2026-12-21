//! Pipeline: the steps that turn a revision's router files into the extraction. [`defaults`] is the `phoenix-routes`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Options, Routing};
use projections_extractor_sdk::pipeline;

/// Finds each router file and reads it.
pub const STAGE_FILES: &str = "phoenix-routes/files";
/// Evaluates the router modules each file defines with the router DSL ([`Routing::dsl`]).
pub const STAGE_EVALUATE: &str = "phoenix-routes/evaluate";
/// Draws each router's routes, pipelines, live sessions and unresolved declarations as entities.
pub const STAGE_ENTITIES: &str = "phoenix-routes/entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl pipeline::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Routings>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
/// It stays at `pipeline::Pipeline`, since the crate root's [`Pipeline`](crate::Pipeline) is a Phoenix router pipeline.
pub type Pipeline = pipeline::Pipeline<Routings>;

/// The files stage ([`STAGE_FILES`]): the router files `router` selects ([`Options::router`]), or every application's.
pub fn files(router: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_FILES, move |routing| routing.read_files(router.as_deref()))
}

/// The evaluate stage ([`STAGE_EVALUATE`]): the router modules each file defines, with the router DSL.
pub fn evaluate() -> Stage {
    Stage::new(STAGE_EVALUATE, |routing| routing.evaluate())
}

/// The entities stage ([`STAGE_ENTITIES`]): each router's routes, pipelines, live sessions and unresolved declarations.
pub fn entities_stage() -> Stage {
    Stage::new(STAGE_ENTITIES, |routing| routing.draw())
}

/// The `phoenix-routes` built-in: its stages, in order, the files stage given [`Options::router`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![files(options.router.clone()), evaluate(), entities_stage()])
}
