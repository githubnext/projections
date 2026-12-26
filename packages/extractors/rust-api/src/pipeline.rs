//! Stages: the steps that turn a crate's rustdoc JSON into the extraction. [`defaults`] is the `rust-public-api`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Api, Build, Options};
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

/// The rustdoc stage ([`STAGE_RUSTDOC`]): the rustdoc JSON file `rustdoc_json` names imported, or the crate documented
/// with `cargo rustdoc` as `build` says ([`Options::rustdoc_json`], [`Options::build`]).
pub fn rustdoc_stage(rustdoc_json: Option<String>, build: Build) -> Stage {
    Stage::new(STAGE_RUSTDOC, move |api| api.read_rustdoc(rustdoc_json.as_deref(), &build))
}

/// The declarations stage ([`STAGE_DECLARATIONS`]): the rustdoc JSON converted into the crate's declarations.
pub fn declarations() -> Stage {
    Stage::new(STAGE_DECLARATIONS, |api| api.convert())
}

/// The `rust-public-api` built-in: its stages, in order, the rustdoc stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        rustdoc_stage(options.rustdoc_json.clone(), options.build.clone()),
        declarations(),
    ])
}
