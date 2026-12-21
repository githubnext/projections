//! Stages: the steps that turn a project's Python packages into the extraction. [`defaults`] is the
//! `python-public-api` built-in; an extension is the defaults with stages of its own put before or after a named one,
//! or one replaced.

use crate::{Api, Options};
use projections_extractor_sdk::pipeline;

/// Reads the manifest, and finds the packages the project publishes.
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

/// The packages stage ([`STAGE_PACKAGES`]): the manifest in `root`, and the packages `names` names or it publishes
/// ([`Options::root`], [`Options::packages`]).
pub fn packages(root: String, names: Vec<String>) -> Stage {
    Stage::new(STAGE_PACKAGES, move |api| api.find_packages(&root, &names))
}

/// The modules stage ([`STAGE_MODULES`]): each package's modules and their sources.
pub fn modules() -> Stage {
    Stage::new(STAGE_MODULES, |api| api.read_modules())
}

/// The parse stage ([`STAGE_PARSE`]): the helper parses the modules with the interpreter `python` names
/// ([`Options::python`]), else the first default launcher that runs it.
pub fn parse(python: Option<String>) -> Stage {
    Stage::new(STAGE_PARSE, move |api| api.parse(python.as_deref()))
}

/// The `python-public-api` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        packages(options.root.clone(), options.packages.clone()),
        modules(),
        parse(options.python.clone()),
    ])
}
