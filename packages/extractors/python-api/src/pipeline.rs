//! Stages: the steps that turn a project's Python packages into the extraction. [`defaults`] is the
//! `python-public-api` built-in; an extension is the defaults with stages of its own put before or after a named one,
//! or one replaced.

use crate::Api;
use projections_extractor_sdk::pipeline;

/// Reads the inputs and the manifest, and finds the packages the project publishes.
pub const STAGE_PACKAGES: &str = "python-public-api/packages";
/// Lists each package's modules and reads their sources.
pub const STAGE_MODULES: &str = "python-public-api/modules";
/// Has the helper parse the modules with Python's `ast` into the public declarations and what contains them.
pub const STAGE_PARSE: &str = "python-public-api/parse";

/// The family of [`Api`]s, whatever context they borrow.
pub enum Apis {}

impl pipeline::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Apis>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Apis>;

/// The `python-public-api` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PACKAGES, |api| api.find_packages()),
        Stage::new(STAGE_MODULES, |api| api.read_modules()),
        Stage::new(STAGE_PARSE, |api| api.parse()),
    ])
}
