//! Passes: the steps that turn a revision's `go.mod` into the extraction. [`defaults`] is the `go-dependencies`
//! built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Modules;
use projections_extractor_sdk::passes;

/// Reads `inputs.module`'s `go.mod` ([`Modules::gomod`]).
pub const PASS_MANIFEST: &str = "manifest";
/// Lists each module the `go.mod` requires once, with the replacement that applies to it ([`Modules::requirements`]).
pub const PASS_REQUIREMENTS: &str = "requirements";
/// Draws the module and each module it requires.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Modules`] states, whatever context they borrow.
pub enum ModulesFamily {}

impl passes::State for ModulesFamily {
    type At<'c> = Modules<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<ModulesFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<ModulesFamily>;

/// The `go-dependencies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_MANIFEST, |modules| modules.read_manifest()),
        Pass::new(PASS_REQUIREMENTS, |modules| modules.list_requirements()),
        Pass::new(PASS_GRAPH, |modules| modules.draw()),
    ])
}
