//! Stages: the steps that turn a Swift package's manifests and pins into the extraction. [`defaults`] is the
//! `swift-package-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::Dependencies;
use crate::constants::{STAGE_GRAPH, STAGE_LIMITATIONS, STAGE_PACKAGES, STAGE_PINS};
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

/// The `swift-package-dependencies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PACKAGES, |dependencies| dependencies.read_packages()),
        Stage::new(STAGE_PINS, |dependencies| dependencies.read_pins()),
        Stage::new(STAGE_GRAPH, |dependencies| {
            dependencies.draw();
            Ok(())
        }),
        Stage::new(STAGE_LIMITATIONS, |dependencies| dependencies.limit()),
    ])
}
