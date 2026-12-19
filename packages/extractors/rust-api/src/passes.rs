//! Passes: the steps that turn a crate's rustdoc JSON into the extraction. [`defaults`] is the `rust-public-api`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Api;
use projections_extractor_sdk::passes;

/// Imports the rustdoc JSON, or documents the crate with `cargo rustdoc`, with the crates its re-exports expand.
pub const PASS_RUSTDOC: &str = "rustdoc";
/// Converts the rustdoc JSON into the crate's public declarations.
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

/// The `rust-public-api` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_RUSTDOC, |api| api.read_rustdoc()),
        Pass::new(PASS_DECLARATIONS, |api| api.convert()),
    ])
}
