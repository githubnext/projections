//! Stages: the steps that turn a revision's files into the extraction. [`defaults`] is the `code-statistics`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Options, Statistics};
use projections_extractor_sdk::pipeline;

/// Selects the files to count, each with its language and whether it's a test ([`files`], [`Statistics::files`]).
pub const STAGE_FILES: &str = "code-statistics/files";
/// Reads and counts each file, skipping those it can't ([`counts`], [`Statistics::counted`]).
pub const STAGE_COUNTS: &str = "code-statistics/counts";
/// Adds each file's counts to its language's ([`languages`], [`Statistics::languages`]).
pub const STAGE_LANGUAGES: &str = "code-statistics/languages";
/// Draws an entity for each language ([`entities`], [`Statistics::entities`]).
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

/// The files stage ([`STAGE_FILES`]): the revision's files `options` select, each with its language and whether it's a
/// test ([`Options`], read and checked by [`crate::options()`]).
pub fn files(options: Options) -> Stage {
    Stage::new(STAGE_FILES, move |statistics| statistics.select_files(&options))
}

/// The counts stage ([`STAGE_COUNTS`]): each file read and counted.
pub fn counts() -> Stage {
    Stage::new(STAGE_COUNTS, |statistics| statistics.count_files())
}

/// The languages stage ([`STAGE_LANGUAGES`]): each file's counts added to its language's.
pub fn languages() -> Stage {
    Stage::new(STAGE_LANGUAGES, |statistics| statistics.add_up())
}

/// The entities stage ([`STAGE_ENTITIES`]): an entity for each language.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |statistics| statistics.draw())
}

/// The `code-statistics` built-in: its stages, in order, the files stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![files(options.clone()), counts(), languages(), entities()])
}
