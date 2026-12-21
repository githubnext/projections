//! Stages: the steps that turn the commands a definition names into the extraction. [`defaults`] is the
//! `command-output` built-in; an extension is the defaults with stages of its own put before or after a named one, or
//! one replaced.

use crate::{Command, Options, Results};
use projections_extractor_sdk::pipeline;

/// Reads the commands the definition names ([`Results::commands`]).
pub const STAGE_COMMANDS: &str = "command-output/commands";
/// Runs each command in order, once trusted, capturing and checking its stdout ([`Results::captured`]).
pub const STAGE_RUN: &str = "command-output/run";
/// Draws an entity for each output ([`Results::entities`]).
pub const STAGE_ENTITIES: &str = "command-output/entities";

/// The family of [`Results`] states, whatever context they borrow.
pub enum ResultsFamily {}

impl pipeline::State for ResultsFamily {
    type At<'c> = Results<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<ResultsFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<ResultsFamily>;

/// The commands stage ([`STAGE_COMMANDS`]): `commands` ([`Options::commands`]), checked as `inputs.commands` is.
pub fn commands(commands: Vec<Command>) -> Stage {
    Stage::new(STAGE_COMMANDS, move |results| results.read_commands(&commands))
}

/// The run stage ([`STAGE_RUN`]): each command, in order, once the invocation is trusted.
pub fn run_stage() -> Stage {
    Stage::new(STAGE_RUN, |results| results.run_commands())
}

/// The entities stage ([`STAGE_ENTITIES`]): an entity for each output.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |results| results.draw())
}

/// The `command-output` built-in: its stages, in order, the commands stage given [`Options::commands`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![commands(options.commands.clone()), run_stage(), entities()])
}
