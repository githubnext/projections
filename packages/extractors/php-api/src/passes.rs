//! Passes: the steps that turn a Composer package's sources into the extraction. [`defaults`] is the `php-public-api`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Api;
use projections_extractor_sdk::passes;

/// Reads the inputs, `composer.json` and the sources it autoloads.
pub const PASS_MANIFEST: &str = "manifest";
/// Reads each source's declarations.
pub const PASS_PARSE: &str = "parse";
/// Writes the public declarations.
pub const PASS_DECLARATIONS: &str = "declarations";

/// The family of [`Api`]s, whatever context they borrow.
pub enum Apis {}

impl passes::State for Apis {
    type At<'c> = Api<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Apis>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Apis>;

/// The `php-public-api` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_MANIFEST, |api| api.read_manifest()),
        Pass::new(PASS_PARSE, |api| api.parse()),
        Pass::new(PASS_DECLARATIONS, |api| api.declare()),
    ])
}
