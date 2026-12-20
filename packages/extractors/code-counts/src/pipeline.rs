//! Stages: the steps that turn a revision's files into the extraction. [`defaults`] is the `code-statistics`
//! built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Statistics;
use projections_extractor_sdk::pipeline;

/// Reads the definition's inputs ([`Statistics::options`]).
pub const STAGE_OPTIONS: &str = "code-statistics/options";
/// Selects the files to count, each with its language and whether it's a test ([`Statistics::files`]).
pub const STAGE_FILES: &str = "code-statistics/files";
/// Reads and counts each file, skipping those it can't ([`Statistics::counted`]).
pub const STAGE_COUNTS: &str = "code-statistics/counts";
/// Adds each file's counts to its language's ([`Statistics::languages`]).
pub const STAGE_LANGUAGES: &str = "code-statistics/languages";
/// Draws an entity for each language ([`Statistics::entities`]).
pub const STAGE_ENTITIES: &str = "code-statistics/entities";

/// The family of [`Statistics`] states, whatever context they borrow.
pub enum StatisticsFamily {}

impl pipeline::State for StatisticsFamily {
    type At<'c> = Statistics<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<StatisticsFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<StatisticsFamily>;

/// The `code-statistics` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_OPTIONS, |statistics| statistics.read_options()),
        Stage::new(STAGE_FILES, |statistics| statistics.select_files()),
        Stage::new(STAGE_COUNTS, |statistics| statistics.count_files()),
        Stage::new(STAGE_LANGUAGES, |statistics| statistics.add_up()),
        Stage::new(STAGE_ENTITIES, |statistics| statistics.draw()),
    ])
}
