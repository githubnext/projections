//! Stages: the steps that turn a revision's `go.mod` into the extraction. [`defaults`] is the `go-dependencies`
//! built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Modules;
use projections_extractor_sdk::pipeline;

/// Reads `inputs.module`'s `go.mod` ([`Modules::gomod`]).
pub const STAGE_MANIFEST: &str = "go-dependencies/manifest";
/// Lists each module the `go.mod` requires once, with the replacement that applies to it ([`Modules::requirements`]).
pub const STAGE_REQUIREMENTS: &str = "go-dependencies/requirements";
/// Draws the module and each module it requires.
pub const STAGE_GRAPH: &str = "go-dependencies/graph";

/// The family of [`Modules`] states, whatever context they borrow.
pub enum ModulesFamily {}

impl pipeline::State for ModulesFamily {
    type At<'c> = Modules<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<ModulesFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<ModulesFamily>;

/// The `go-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_MANIFEST, |modules| modules.read_manifest()),
        Stage::new(STAGE_REQUIREMENTS, |modules| modules.list_requirements()),
        Stage::new(STAGE_GRAPH, |modules| modules.draw()),
    ])
}
