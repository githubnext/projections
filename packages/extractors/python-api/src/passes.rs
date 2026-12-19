//! Passes: the steps that turn a project's Python packages into the extraction. [`defaults`] is the
//! `python-public-api` built-in; an extension is the defaults with passes of its own put before or after a named one,
//! or one replaced.

use crate::Api;
use projections_extractor_sdk::passes;

/// Reads the inputs and the manifest, and finds the packages the project publishes.
pub const PASS_PACKAGES: &str = "packages";
/// Lists each package's modules and reads their sources.
pub const PASS_MODULES: &str = "modules";
/// Has the helper parse the modules with Python's `ast` into the public declarations and what contains them.
pub const PASS_PARSE: &str = "parse";

/// The family of [`Api`]s, whatever context they borrow.
pub enum Apis {}

impl passes::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Apis>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Apis>;

/// The `python-public-api` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_PACKAGES, |api| api.find_packages()),
        Pass::new(PASS_MODULES, |api| api.read_modules()),
        Pass::new(PASS_PARSE, |api| api.parse()),
    ])
}
