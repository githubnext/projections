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

/// Once given, the files to count are selected, each with its language and whether it's a test ([`files`] gives it).
pub const GUARANTEE_FILES_SELECTED: &str = "code-statistics/guarantee/files-selected";
/// Once given, each selected file is read and counted, or skipped ([`counts`] gives it).
pub const GUARANTEE_FILES_COUNTED: &str = "code-statistics/guarantee/files-counted";
/// Once given, each counted file's counts are added to its language's ([`languages`] gives it, checked: every counted
/// file's language has counts).
pub const GUARANTEE_LANGUAGES_ADDED_UP: &str = "code-statistics/guarantee/languages-added-up";
/// Once given, each language is drawn as an entity ([`entities`] gives it, checked: there are as many entities as
/// languages, at least).
pub const GUARANTEE_ENTITIES_DRAWN: &str = "code-statistics/guarantee/entities-drawn";

/// The family of [`Statistics`] states, whatever context they borrow.
pub enum StatisticsFamily {}

impl pipeline::State for StatisticsFamily {
    type At<'c> = Statistics<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<StatisticsFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<StatisticsFamily>;

/// What a stage promises the stages after it (decision 0231).
pub type Guarantee = pipeline::Guarantee<StatisticsFamily>;

/// The built-in's guarantees, each with its check where it has one: what an extension's stage gives, in place of the
/// built-in's or not, to keep its promise.
pub fn guarantees() -> Vec<Guarantee> {
    vec![
        Guarantee::from_value(GUARANTEE_FILES_SELECTED),
        Guarantee::from_value(GUARANTEE_FILES_COUNTED),
        Guarantee::from_value(GUARANTEE_LANGUAGES_ADDED_UP).checked(|statistics: &Statistics| {
            statistics
                .counted
                .iter()
                .all(|counted| statistics.languages.contains_key(&counted.language))
        }),
        Guarantee::from_value(GUARANTEE_ENTITIES_DRAWN)
            .checked(|statistics: &Statistics| statistics.entities.len() >= statistics.languages.len()),
    ]
}

/// The built-in's guarantee whose value is `value`, with its check.
fn guarantee(value: &str) -> Guarantee {
    let found = guarantees().into_iter().find(|guarantee| guarantee.value() == value);
    found.unwrap_or_else(|| Guarantee::from_value(value))
}

/// The files stage ([`STAGE_FILES`]): the revision's files `options` select, each with its language and whether it's a
/// test ([`Options`], read and checked by [`crate::options()`]).
pub fn files(options: Options) -> Stage {
    Stage::new(STAGE_FILES, move |statistics| statistics.select_files(&options)).gives(&guarantee(GUARANTEE_FILES_SELECTED))
}

/// The counts stage ([`STAGE_COUNTS`]): each file read and counted.
pub fn counts() -> Stage {
    Stage::new(STAGE_COUNTS, |statistics| statistics.count_files())
        .needs(&guarantee(GUARANTEE_FILES_SELECTED))
        .gives(&guarantee(GUARANTEE_FILES_COUNTED))
}

/// The languages stage ([`STAGE_LANGUAGES`]): each file's counts added to its language's.
pub fn languages() -> Stage {
    Stage::new(STAGE_LANGUAGES, |statistics| statistics.add_up())
        .needs(&guarantee(GUARANTEE_FILES_COUNTED))
        .gives(&guarantee(GUARANTEE_LANGUAGES_ADDED_UP))
}

/// The entities stage ([`STAGE_ENTITIES`]): an entity for each language.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |statistics| statistics.draw())
        .needs(&guarantee(GUARANTEE_LANGUAGES_ADDED_UP))
        .gives(&guarantee(GUARANTEE_ENTITIES_DRAWN))
}

/// The `code-statistics` built-in: its stages, in order, the files stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![files(options.clone()), counts(), languages(), entities()])
}
