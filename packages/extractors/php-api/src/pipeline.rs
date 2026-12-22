//! Stages: the steps that turn a Composer package's sources into the extraction. [`defaults`] is the `php-public-api`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Api, Options};
use projections_extractor_sdk::pipeline;

/// Reads `composer.json` in [`Options::root`](crate::Options::root) and the sources it autoloads.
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

/// The manifest stage ([`STAGE_MANIFEST`]): `composer.json` in `root` ([`Options::root`]) and the sources it autoloads.
pub fn manifest(root: String) -> Stage {
    Stage::new(STAGE_MANIFEST, move |api| api.read_manifest(&root))
}

/// The parse stage ([`STAGE_PARSE`]): each source's declarations.
pub fn parse() -> Stage {
    Stage::new(STAGE_PARSE, |api| api.parse())
}

/// The declarations stage ([`STAGE_DECLARATIONS`]): the public declarations in `namespaces` ([`Options::namespaces`];
/// none for every namespace), as `api/v0`.
pub fn declarations(namespaces: Vec<String>) -> Stage {
    Stage::new(STAGE_DECLARATIONS, move |api| api.declare(&namespaces))
}

/// The `php-public-api` built-in: its stages, in order, the manifest stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        manifest(options.root.clone()),
        parse(),
        declarations(options.namespaces.clone()),
    ])
}
