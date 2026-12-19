//! Stages: the steps that turn a Composer package's sources into the extraction. [`defaults`] is the `php-public-api`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Api;
use projections_extractor_sdk::pipeline;

/// Reads the inputs, `composer.json` and the sources it autoloads.
pub const STAGE_MANIFEST: &str = "php-public-api/manifest";
/// Reads each source's declarations.
pub const STAGE_PARSE: &str = "php-public-api/parse";
/// Writes the public declarations.
pub const STAGE_DECLARATIONS: &str = "php-public-api/declarations";

/// The family of [`Api`]s, whatever context they borrow.
pub enum Apis {}

impl pipeline::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Apis>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Apis>;

/// The `php-public-api` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_MANIFEST, |api| api.read_manifest()),
        Stage::new(STAGE_PARSE, |api| api.parse()),
        Stage::new(STAGE_DECLARATIONS, |api| api.declare()),
    ])
}
