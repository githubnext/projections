//! Stages: the steps that turn a revision's files into the extraction. [`defaults`] is the `code-statistics`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{KIND, Options, Statistics};
use projections_extractor_sdk::pipeline;
use std::collections::HashSet;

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
/// Once given, each counted file's counts are added to its language's ([`languages`] gives it, checked: each counted
/// file is among the paths its language's counts add up).
pub const GUARANTEE_LANGUAGES_ADDED_UP: &str = "code-statistics/guarantee/languages-added-up";
/// Once given, each language is drawn as an entity ([`entities`] gives it, checked: each language's entity is
/// drawn).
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
        Guarantee::from_value(GUARANTEE_LANGUAGES_ADDED_UP).checked(added_up),
        Guarantee::from_value(GUARANTEE_ENTITIES_DRAWN).checked(drawn),
    ]
}

/// Whether each counted file is added to its language's counts: among the paths they add up.
fn added_up(statistics: &Statistics) -> bool {
    let tallied: HashSet<(&str, &str)> = statistics
        .languages
        .iter()
        .flat_map(|(language, tally)| tally.paths.iter().map(move |path| (language.as_str(), path.as_str())))
        .collect();
    statistics
        .counted
        .iter()
        .all(|counted| tallied.contains(&(counted.language.as_str(), counted.path.as_str())))
}

/// Whether each language's entity, `language:<name>`, is drawn.
fn drawn(statistics: &Statistics) -> bool {
    let ids: HashSet<&str> = statistics.entities.iter().filter_map(|entity| entity["id"].as_str()).collect();
    statistics
        .languages
        .keys()
        .all(|language| ids.contains(format!("{KIND}:{language}").as_str()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Counted, Lines, Tally};
    use projections_extractor_sdk::testing;
    use serde_json::json;

    /// Whether the guarantee `value` holds of `statistics`.
    fn holds(value: &str, statistics: &mut Statistics) -> bool {
        Stage::new("check", |_| Ok(())).gives(&guarantee(value)).run(statistics).is_ok()
    }

    #[test]
    fn a_language_added_up_counts_each_of_its_files_and_is_drawn_by_its_own_entity() {
        let root = tempfile::tempdir().unwrap();
        let cx = testing::context(root.path(), json!({"id": "statistics", "extractor": "code-statistics"}));
        let mut statistics = Statistics::new(&cx);
        for path in ["src/a.rs", "src/b.rs"] {
            statistics.counted.push(Counted {
                path: path.to_owned(),
                language: "Rust".to_owned(),
                test: false,
                lines: Lines::default(),
                bytes: 1,
            });
        }
        // An empty tally, or one of only some of the language's files, doesn't add them up.
        statistics.languages.insert("Rust".to_owned(), Tally::default());
        assert!(!holds(GUARANTEE_LANGUAGES_ADDED_UP, &mut statistics));
        let (first, second) = (statistics.counted[0].clone(), statistics.counted[1].clone());
        statistics.languages.get_mut("Rust").unwrap().add(&first);
        assert!(!holds(GUARANTEE_LANGUAGES_ADDED_UP, &mut statistics));
        statistics.languages.get_mut("Rust").unwrap().add(&second);
        assert!(holds(GUARANTEE_LANGUAGES_ADDED_UP, &mut statistics));
        // Another stage's entity isn't the language's.
        statistics.entities.push(json!({"id": "owner:web"}));
        assert!(!holds(GUARANTEE_ENTITIES_DRAWN, &mut statistics));
        statistics.entities.push(json!({"id": "language:Rust"}));
        assert!(holds(GUARANTEE_ENTITIES_DRAWN, &mut statistics));
    }
}
