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

/// Once given, the commands to run are read and checked ([`commands`] gives it).
pub const GUARANTEE_COMMANDS_READ: &str = "command-output/guarantee/commands-read";
/// Once given, what each command printed is captured ([`run_stage`] gives it, checked: there are as many outputs as
/// commands, at least).
pub const GUARANTEE_OUTPUTS_CAPTURED: &str = "command-output/guarantee/outputs-captured";
/// Once given, each output is drawn as an entity ([`entities`] gives it, checked: there are as many entities as
/// outputs, at least).
pub const GUARANTEE_OUTPUTS_DRAWN: &str = "command-output/guarantee/outputs-drawn";

/// The family of [`Results`] states, whatever context they borrow.
pub enum ResultsFamily {}

impl pipeline::State for ResultsFamily {
    type At<'c> = Results<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<ResultsFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<ResultsFamily>;

/// What a stage promises the stages after it (decision 0231).
pub type Guarantee = pipeline::Guarantee<ResultsFamily>;

/// The built-in's guarantees, each with its check where it has one: what an extension's stage gives, in place of the
/// built-in's or not, to keep its promise.
pub fn guarantees() -> Vec<Guarantee> {
    vec![
        Guarantee::from_value(GUARANTEE_COMMANDS_READ),
        Guarantee::from_value(GUARANTEE_OUTPUTS_CAPTURED).checked(|results: &Results| results.captured.len() >= results.commands.len()),
        Guarantee::from_value(GUARANTEE_OUTPUTS_DRAWN).checked(|results: &Results| results.entities.len() >= results.captured.len()),
    ]
}

/// The built-in's guarantee whose value is `value`, with its check.
fn guarantee(value: &str) -> Guarantee {
    let found = guarantees().into_iter().find(|guarantee| guarantee.value() == value);
    found.unwrap_or_else(|| Guarantee::from_value(value))
}

/// The commands stage ([`STAGE_COMMANDS`]): `commands` ([`Options::commands`]), checked as `inputs.commands` is.
pub fn commands(commands: Vec<Command>) -> Stage {
    Stage::new(STAGE_COMMANDS, move |results| results.read_commands(&commands)).gives(&guarantee(GUARANTEE_COMMANDS_READ))
}

/// The run stage ([`STAGE_RUN`]): each command, in order, once the invocation is trusted.
pub fn run_stage() -> Stage {
    Stage::new(STAGE_RUN, |results| results.run_commands())
        .needs(&guarantee(GUARANTEE_COMMANDS_READ))
        .gives(&guarantee(GUARANTEE_OUTPUTS_CAPTURED))
}

/// The entities stage ([`STAGE_ENTITIES`]): an entity for each output.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |results| results.draw())
        .needs(&guarantee(GUARANTEE_OUTPUTS_CAPTURED))
        .gives(&guarantee(GUARANTEE_OUTPUTS_DRAWN))
}

/// The `command-output` built-in: its stages, in order, the commands stage given [`Options::commands`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![commands(options.commands.clone()), run_stage(), entities()])
}
