//! Stages: the steps that turn a revision's `go.mod` into the extraction, a factory for each. [`defaults`] is the
//! `go-dependencies` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::{Modules, Options};
use projections_extractor_sdk::pipeline;

/// Reads the module's `go.mod` ([`Modules::gomod`]).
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

/// The manifest stage ([`STAGE_MANIFEST`]): reads the `go.mod` of the module in `directory` ([`Options::module`]).
pub fn manifest(directory: String) -> Stage {
    Stage::new(STAGE_MANIFEST, move |modules| modules.read_manifest(&directory))
}

/// The requirements stage ([`STAGE_REQUIREMENTS`]): each module the `go.mod` requires, once.
pub fn requirements() -> Stage {
    Stage::new(STAGE_REQUIREMENTS, |modules| modules.list_requirements())
}

/// The graph stage ([`STAGE_GRAPH`]): the module and each module it requires.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |modules| {
        let drawn = modules.entities.len();
        modules.draw()?;
        // What the lockfile says is drawn as it says it, never as a number.
        if let Some(entities) = modules.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The `go-dependencies` built-in: its stages, in order, the manifest stage given [`Options::module`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![manifest(options.module.clone()), requirements(), graph()])
}
