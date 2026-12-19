//! Passes: the steps that turn a revision's AppHosts into the extraction. [`defaults`] is the `aspire-app-model`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::AppModel;
use projections_extractor_sdk::passes;

/// Reads the inputs and finds the AppHosts: their files, projects, constants and helper files.
pub const PASS_HOSTS: &str = "hosts";
/// Evaluates each AppHost's source into its resources and their relationships.
pub const PASS_EVALUATE: &str = "evaluate";
/// Draws the AppHosts, their resources and relationships.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`AppModel`]s, whatever context they borrow.
pub enum AppModels {}

impl passes::State for AppModels {
    type At<'c> = AppModel<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<AppModels>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<AppModels>;

/// The `aspire-app-model` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_HOSTS, |model| model.find_hosts()),
        Pass::new(PASS_EVALUATE, |model| model.evaluate()),
        Pass::new(PASS_GRAPH, |model| model.draw()),
    ])
}
