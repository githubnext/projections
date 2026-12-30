//! Stages: the steps that turn a Swift package's manifests and pins into the extraction. [`defaults`] is the
//! `swift-package-dependencies` built-in; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::constants::{STAGE_GRAPH, STAGE_LIMITATIONS, STAGE_PACKAGES, STAGE_PINS};
use crate::{Dependencies, Mode, Options};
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

/// The packages stage ([`STAGE_PACKAGES`]): the package in `root` and every local package it depends on, read as
/// `mode` says ([`Options`]).
pub fn packages(root: String, mode: Mode) -> Stage {
    Stage::new(STAGE_PACKAGES, move |dependencies| dependencies.read_packages(&root, &mode))
}

/// The pins stage ([`STAGE_PINS`]): what the `Package.resolved` of the package in `root` pins ([`Options::root`]).
pub fn pins(root: String) -> Stage {
    Stage::new(STAGE_PINS, move |dependencies| dependencies.read_pins(&root))
}

/// The graph stage ([`STAGE_GRAPH`]): each package's targets and products and what they depend on.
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

/// The limitations stage ([`STAGE_LIMITATIONS`]): the version-specific manifests a static read left out.
pub fn limitations_stage() -> Stage {
    Stage::new(STAGE_LIMITATIONS, |dependencies| dependencies.limit())
}

/// The `swift-package-dependencies` built-in: its stages, in order, the packages and pins stages given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        packages(options.root.clone(), options.mode.clone()),
        pins(options.root.clone()),
        graph(),
        limitations_stage(),
    ])
}
