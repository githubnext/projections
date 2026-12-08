//! The rule for which tsconfig a package's `typescript-public-api` proposal reads: of the package's [`candidates`], the
//! one with the highest [`Rank`], ties going to the path that sorts first. What each candidate covers is worked out by
//! [`super::plan`]; this module owns which candidates there are and how they are ordered.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::Path;

use super::tsconfig::{self, Tsconfig};

/// The tsconfig files a package in `directory` may be read with: those beside its manifest, and those they reference
/// within the package, except solution tsconfigs, which stand for the projects they reference.
pub(super) fn candidates(project: &Path, files: &[String], directory: &str) -> Vec<Tsconfig> {
    let beside: Vec<Tsconfig> = files
        .iter()
        .filter(|file| tsconfig::parent(file) == directory)
        .filter(|file| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.starts_with("tsconfig") && name.ends_with(".json")
        })
        .filter_map(|file| Tsconfig::read(project, file))
        .collect();
    let within = |path: &String| directory.is_empty() || path.starts_with(&format!("{directory}/"));
    let referenced: BTreeSet<&String> = beside
        .iter()
        .flat_map(|config| &config.references)
        .filter(|path| within(path) && !beside.iter().any(|config| &config.path == *path))
        .collect();
    let referenced: Vec<Tsconfig> = referenced.into_iter().filter_map(|path| Tsconfig::read(project, path)).collect();
    beside.into_iter().chain(referenced).filter(|config| !config.solution()).collect()
}

/// Whether a file is a test, which a tsconfig for the package's API needn't include.
pub(super) fn test(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.contains(".test.") || name.contains(".spec.")
}

/// How well a tsconfig suits a package's proposal, compared field by field in order: the higher, the better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Rank {
    /// How many of the package's entry points have a source it covers.
    reached: usize,
    /// How few tests it includes, which may not compile with the package's own options.
    tests: Reverse<usize>,
    /// Whether it is a `tsconfig.json`, the one an editor reads.
    named: bool,
}

impl Rank {
    /// The rank of `config`, which covers `covered` and reaches `reached` of the package's entry points.
    pub(super) fn of(config: &Tsconfig, covered: &[&String], reached: usize) -> Self {
        Self {
            reached,
            tests: Reverse(covered.iter().filter(|file| test(file)).count()),
            named: config.path.rsplit('/').next() == Some("tsconfig.json"),
        }
    }
}

/// The best ranked of `ranked`, ties going to the path that sorts first, with what was worked out for it.
pub(super) fn best<T>(ranked: impl IntoIterator<Item = (Rank, Tsconfig, T)>) -> Option<(Tsconfig, T)> {
    ranked
        .into_iter()
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.path.cmp(&a.1.path)))
        .map(|(_, config, worked)| (config, worked))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(path: &str) -> Tsconfig {
        let mut config = Tsconfig::default();
        config.path = path.to_owned();
        config
    }

    #[test]
    fn reaching_more_entry_points_outranks_fewer_tests_and_the_name() {
        let tests = ["src/a.test.ts".to_owned()];
        let tested: Vec<&String> = tests.iter().collect();
        let broad = Rank::of(&config("tsconfig.json"), &tested, 2);
        let narrow = Rank::of(&config("tsconfig.build.json"), &[], 1);
        assert!(broad > narrow);
        // Reaching as many, the one with fewer tests, then `tsconfig.json`.
        assert!(Rank::of(&config("tsconfig.build.json"), &[], 2) > broad);
        assert!(Rank::of(&config("tsconfig.json"), &[], 1) > narrow);
    }

    #[test]
    fn a_tie_goes_to_the_path_that_sorts_first() {
        let rank = Rank::of(&config("b/tsconfig.json"), &[], 1);
        let chosen = best([(rank, config("b/tsconfig.json"), 'b'), (rank, config("a/tsconfig.json"), 'a')]);
        assert_eq!(
            chosen.map(|(config, worked)| (config.path, worked)),
            Some(("a/tsconfig.json".to_owned(), 'a'))
        );
        assert!(best(Vec::<(Rank, Tsconfig, ())>::new()).is_none());
    }
}
