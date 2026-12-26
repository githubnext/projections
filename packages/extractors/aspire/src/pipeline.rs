//! Stages: the steps that turn a revision's AppHosts into the extraction. [`defaults`] is the `aspire-app-model`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{AppModel, Kinds, Options};
use projections_extractor_sdk::pipeline;

/// Finds the AppHosts among the files [`Options`] select: their files, projects, constants and helper files.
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

/// The hosts stage ([`STAGE_HOSTS`]): the AppHosts among the C# files `include` selects but `exclude` doesn't, those in
/// test projects only when `include_tests` ([`Options`]).
pub fn hosts(include: Vec<String>, exclude: Vec<String>, include_tests: bool) -> Stage {
    Stage::new(STAGE_HOSTS, move |model| model.find_hosts(&include, &exclude, include_tests))
}

/// The evaluate stage ([`STAGE_EVALUATE`]): the AppHosts' source, each `Add*` method's resource named by `kinds`:
/// Aspire's ([`Kinds::aspire`]), or those with a team's integration methods defined.
pub fn evaluate(kinds: Kinds) -> Stage {
    Stage::new(STAGE_EVALUATE, move |model| model.evaluate(&kinds))
}

/// The graph stage ([`STAGE_GRAPH`]): the AppHosts, their resources and how they depend on each other.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |model| model.draw())
}

/// The `aspire-app-model` built-in: its stages, in order, the hosts stage given [`Options`] and the evaluate stage
/// Aspire's kinds.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        hosts(options.include.clone(), options.exclude.clone(), options.include_tests),
        evaluate(Kinds::aspire()),
        graph(),
    ])
}
