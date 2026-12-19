//! Passes: the steps that turn the commands a definition names into the extraction. [`defaults`] is the
//! `command-output` built-in; an extension is the defaults with passes of its own put before or after a named one, or
//! one replaced.

use crate::Results;
use projections_extractor_sdk::passes;

/// Reads the commands the definition names ([`Results::commands`]).
pub const PASS_COMMANDS: &str = "commands";
/// Runs each command in order, once trusted, capturing and checking its stdout ([`Results::captured`]).
pub const PASS_RUN: &str = "run";
/// Draws an entity for each output ([`Results::entities`]).
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Results`] states, whatever context they borrow.
pub enum ResultsFamily {}

impl passes::State for ResultsFamily {
    type At<'c> = Results<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<ResultsFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<ResultsFamily>;

/// The `command-output` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_COMMANDS, |results| results.read_commands()),
        Pass::new(PASS_RUN, |results| results.run_commands()),
        Pass::new(PASS_ENTITIES, |results| results.draw()),
    ])
}
