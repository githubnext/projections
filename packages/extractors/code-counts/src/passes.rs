//! Passes: the steps that turn a revision's files into the extraction. [`defaults`] is the `code-statistics`
//! built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Statistics;
use projections_extractor_sdk::passes;

/// Reads the definition's inputs ([`Statistics::options`]).
pub const PASS_OPTIONS: &str = "options";
/// Selects the files to count, each with its language and whether it's a test ([`Statistics::files`]).
pub const PASS_FILES: &str = "files";
/// Reads and counts each file, skipping those it can't ([`Statistics::counted`]).
pub const PASS_COUNTS: &str = "counts";
/// Adds each file's counts to its language's ([`Statistics::languages`]).
pub const PASS_LANGUAGES: &str = "languages";
/// Draws an entity for each language ([`Statistics::entities`]).
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Statistics`] states, whatever context they borrow.
pub enum StatisticsFamily {}

impl passes::State for StatisticsFamily {
    type At<'c> = Statistics<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<StatisticsFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<StatisticsFamily>;

/// The `code-statistics` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_OPTIONS, |statistics| statistics.read_options()),
        Pass::new(PASS_FILES, |statistics| statistics.select_files()),
        Pass::new(PASS_COUNTS, |statistics| statistics.count_files()),
        Pass::new(PASS_LANGUAGES, |statistics| statistics.add_up()),
        Pass::new(PASS_ENTITIES, |statistics| statistics.draw()),
    ])
}
