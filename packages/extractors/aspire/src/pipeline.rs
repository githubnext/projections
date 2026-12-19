//! Stages: the steps that turn a revision's AppHosts into the extraction. [`defaults`] is the `aspire-app-model`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::AppModel;
use projections_extractor_sdk::pipeline;

/// Reads the inputs and finds the AppHosts: their files, projects, constants and helper files.
pub const STAGE_HOSTS: &str = "aspire-app-model/hosts";
/// Evaluates each AppHost's source into its resources and their relationships.
pub const STAGE_EVALUATE: &str = "aspire-app-model/evaluate";
/// Draws the AppHosts, their resources and relationships.
pub const STAGE_GRAPH: &str = "aspire-app-model/graph";

/// The family of [`AppModel`]s, whatever context they borrow.
pub enum AppModels {}

impl pipeline::State for AppModels {
    type At<'c> = AppModel<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<AppModels>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<AppModels>;

/// The `aspire-app-model` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_HOSTS, |model| model.find_hosts()),
        Stage::new(STAGE_EVALUATE, |model| model.evaluate()),
        Stage::new(STAGE_GRAPH, |model| model.draw()),
    ])
}
