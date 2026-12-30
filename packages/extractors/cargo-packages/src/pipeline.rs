//! Stages: the steps that turn a Cargo workspace's resolved metadata into the extraction. [`defaults`] is the
//! `cargo-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::constants::{STAGE_GRAPH, STAGE_METADATA, STAGE_PACKAGES};
use crate::{Dependencies, Metadata, Options};
use projections_extractor_sdk::pipeline;

/// The family of [`Dependencies`] states, whatever context they borrow.
pub enum DependenciesFamily {}

impl pipeline::State for DependenciesFamily {
    type At<'c> = Dependencies<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<DependenciesFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<DependenciesFamily>;

/// The metadata stage ([`STAGE_METADATA`]): the metadata `metadata` imports, or Cargo's resolve ([`Options`]).
pub fn metadata(metadata: Metadata) -> Stage {
    Stage::new(STAGE_METADATA, move |dependencies| dependencies.read_metadata(&metadata))
}

/// The packages stage ([`STAGE_PACKAGES`]): the metadata's packages and dependencies.
pub fn packages() -> Stage {
    Stage::new(STAGE_PACKAGES, |dependencies| dependencies.read_packages())
}

/// The graph stage ([`STAGE_GRAPH`]): each package and each dependency between two of them.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |dependencies| {
        let drawn = dependencies.entities.len();
        dependencies.draw();
        // What the lockfile says is drawn as it says it, never as a number.
        if let Some(entities) = dependencies.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The `cargo-dependencies` built-in: its stages, in order, the metadata stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![metadata(options.metadata.clone()), packages(), graph()])
}
