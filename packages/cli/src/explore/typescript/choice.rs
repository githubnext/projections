//! The rule for which tsconfig a package's `typescript-public-api` proposal reads: of the package's [`candidates`] and
//! the tsconfig [`nearest`] above each of its entry points' sources, the one with the highest [`Rank`], ties going to the
//! path that sorts first. What each candidate covers is worked out by [`super::plan`]; this module owns which
//! candidates there are and how they are ordered.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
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

/// The nearest `tsconfig.json` above `source` (among `listed`) in a subdirectory of the package in `directory`: the one an
/// editor, and the extractor without `inputs.tsconfig`, checks it with (vite's `src/node/tsconfig.json`), which may map
/// imports the package's own tsconfig files don't.
pub(super) fn nearest(listed: &BTreeSet<&str>, directory: &str, source: &str) -> Option<String> {
    let mut current = tsconfig::parent(source);
    while current != directory && (directory.is_empty() || current.starts_with(&format!("{directory}/"))) {
        let path = format!("{current}/tsconfig.json");
        if listed.contains(path.as_str()) {
            return Some(path);
        }
        current = tsconfig::parent(current);
    }
    None
}

/// The tsconfig files [`nearest`] the entry points' `sources`, read, except those among `known` and solutions.
pub(super) fn nearest_to<'a>(
    project: &Path,
    listed: &BTreeSet<&str>,
    directory: &str,
    sources: impl IntoIterator<Item = &'a String>,
    known: &[&str],
) -> Vec<Tsconfig> {
    sources
        .into_iter()
        .filter_map(|source| nearest(listed, directory, source))
        .filter(|path| !known.contains(&path.as_str()))
        .collect::<BTreeSet<String>>()
        .iter()
        .filter_map(|path| Tsconfig::read(project, path))
        .filter(|config| !config.solution())
        .collect()
}

/// Whether a file is a test, which a tsconfig for the package's API needn't include.
pub(super) fn test(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.contains(".test.") || name.contains(".spec.")
}

/// How well a tsconfig suits a package's proposal, compared field by field in order: the higher, the better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Rank {
    /// Whether it covers the source of any of the package's entry points: one that covers none reads no API.
    reaches: bool,
    /// How few of the package's imports of itself it leaves unresolved: by name, they resolve to its build output,
    /// which isn't committed, unless its `compilerOptions.paths` map them back to sources, so with each left
    /// unresolved the extractor fails at every revision (trpc's `tsconfig.benchmark.json`, which lacks the root
    /// tsconfig's `paths`).
    unresolved: Reverse<usize>,
    /// How many of the package's entry points have a source it covers.
    reached: usize,
    /// How few tests it includes, which may not compile with the package's own options.
    tests: Reverse<usize>,
    /// Whether it is a `tsconfig.json`, the one an editor reads.
    named: bool,
}

impl Rank {
    /// The rank of `config`, which covers `covered` and reaches `reached` of the package's entry points; `imports` are
    /// the package's imports of itself that reach no committed file, by the source that writes them
    /// ([`super::imports::unbuilt_self_imports`]).
    pub(super) fn of(config: &Tsconfig, covered: &[&String], reached: usize, imports: &BTreeMap<String, Vec<String>>) -> Self {
        let unresolved = covered
            .iter()
            .filter_map(|file| imports.get(file.as_str()))
            .flatten()
            .filter(|specifier| !config.paths.iter().any(|pattern| super::imports::matches(pattern, specifier)))
            .collect::<BTreeSet<_>>()
            .len();
        Self {
            reaches: reached > 0,
            unresolved: Reverse(unresolved),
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

    fn none() -> BTreeMap<String, Vec<String>> {
        BTreeMap::new()
    }

    fn config(path: &str) -> Tsconfig {
        let mut config = Tsconfig::default();
        config.path = path.to_owned();
        config
    }

    #[test]
    fn reaching_more_entry_points_outranks_fewer_tests_and_the_name() {
        let tests = ["src/a.test.ts".to_owned()];
        let tested: Vec<&String> = tests.iter().collect();
        let broad = Rank::of(&config("tsconfig.json"), &tested, 2, &none());
        let narrow = Rank::of(&config("tsconfig.build.json"), &[], 1, &none());
        assert!(broad > narrow);
        // Reaching as many, the one with fewer tests, then `tsconfig.json`.
        assert!(Rank::of(&config("tsconfig.build.json"), &[], 2, &none()) > broad);
        assert!(Rank::of(&config("tsconfig.json"), &[], 1, &none()) > narrow);
    }

    #[test]
    fn a_tie_goes_to_the_path_that_sorts_first() {
        let rank = Rank::of(&config("b/tsconfig.json"), &[], 1, &none());
        let chosen = best([(rank, config("b/tsconfig.json"), 'b'), (rank, config("a/tsconfig.json"), 'a')]);
        assert_eq!(
            chosen.map(|(config, worked)| (config.path, worked)),
            Some(("a/tsconfig.json".to_owned(), 'a'))
        );
        assert!(best(Vec::<(Rank, Tsconfig, ())>::new()).is_none());
    }

    #[test]
    fn leaving_fewer_self_imports_unresolved_outranks_reaching_more_and_fewer_tests() {
        let files = ["src/index.ts".to_owned(), "src/index.test.ts".to_owned()];
        let covered: Vec<&String> = files.iter().collect();
        let imports = BTreeMap::from([("src/index.ts".to_owned(), vec!["@acme/server/vendor/x".to_owned()])]);
        let unmapped = Rank::of(&config("tsconfig.benchmark.json"), &covered[..1], 2, &imports);
        let mut mapped = config("tsconfig.json");
        mapped.paths = vec!["@acme/server/*".to_owned()];
        assert!(Rank::of(&mapped, &covered, 1, &imports) > unmapped);
        // Without such imports, the ranking is as before.
        assert!(Rank::of(&mapped, &covered, 1, &none()) < Rank::of(&config("tsconfig.benchmark.json"), &covered[..1], 2, &none()));
        // One that reaches no entry point never wins by resolving more.
        assert!(Rank::of(&mapped, &[], 0, &imports) < unmapped);
    }

    #[test]
    fn the_nearest_tsconfig_is_above_the_source_and_inside_the_package() {
        let listed = BTreeSet::from(["pkg/tsconfig.json", "pkg/src/tsconfig.json", "other/tsconfig.json"]);
        assert_eq!(
            nearest(&listed, "pkg", "pkg/src/node/index.ts").as_deref(),
            Some("pkg/src/tsconfig.json")
        );
        // The package's own directory is the manifest's, whose tsconfig files are candidates already.
        assert_eq!(nearest(&listed, "pkg", "pkg/index.ts"), None);
        assert_eq!(nearest(&listed, "pkg", "other/src/index.ts"), None);
        assert_eq!(nearest(&listed, "", "other/src/index.ts").as_deref(), Some("other/tsconfig.json"));
    }
}
