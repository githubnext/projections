//! Passes: the steps that turn a Cargo workspace's resolved metadata into the extraction. [`defaults`] is the
//! `cargo-dependencies` built-in; an extension is the defaults with passes of its own put before or after a
//! named one, or one replaced.

use crate::Dependencies;
use crate::constants::{PASS_GRAPH, PASS_METADATA, PASS_PACKAGES};
use projections_extractor_sdk::passes;

/// The family of [`Dependencies`] states, whatever context they borrow.
pub enum DependenciesFamily {}

impl passes::State for DependenciesFamily {
    type At<'c> = Dependencies<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<DependenciesFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<DependenciesFamily>;

/// The `cargo-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_METADATA, |dependencies| dependencies.read_metadata()),
        Pass::new(PASS_PACKAGES, |dependencies| dependencies.read_packages()),
        Pass::new(PASS_GRAPH, |dependencies| {
            dependencies.draw();
            Ok(())
        }),
    ])
}
