//! Stages: the steps that turn a crate's rustdoc JSON into the extraction. [`defaults`] is the `rust-public-api`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Api;
use projections_extractor_sdk::pipeline;

/// Imports the rustdoc JSON, or documents the crate with `cargo rustdoc`, with the crates its re-exports expand.
pub const STAGE_RUSTDOC: &str = "rust-public-api/rustdoc";
/// Converts the rustdoc JSON into the crate's public declarations.
pub const STAGE_DECLARATIONS: &str = "rust-public-api/declarations";

/// The family of [`Api`]s, whatever context they borrow.
pub enum Apis {}

impl pipeline::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Apis>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Apis>;

/// The `rust-public-api` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_RUSTDOC, |api| api.read_rustdoc()),
        Stage::new(STAGE_DECLARATIONS, |api| api.convert()),
    ])
}
