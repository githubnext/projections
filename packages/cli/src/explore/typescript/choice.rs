//! The rule for which tsconfig a package's `typescript-public-api` proposal reads: of the package's [`candidates`] and
//! the tsconfig [`nearest`] above each of its entry points' sources, the one with the highest [`Rank`], ties going to the
//! path that sorts first. What each candidate covers is worked out by [`super::plan`]; this module owns which
//! candidates there are and how they are ordered.

use std::cmp::Reverse;
use std::collections::{BTreeSet, VecDeque};
use std::path::Path;
use std::rc::Rc;

use super::imports::{Imports, MOST_READ};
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
    /// How few of the package's imports of itself its program leaves unresolved ([`program`]): by name, they
    /// resolve to its build output, which isn't committed, unless its `compilerOptions.paths` map them back to
    /// sources, so with each left unresolved the extractor fails at every revision (trpc's `tsconfig.benchmark.json`,
    /// which lacks the root tsconfig's `paths`).
    unresolved: Reverse<usize>,
    /// How many of the package's entry points have a source it covers.
    reached: usize,
    /// How few of the repository's other packages its program needs built first ([`super::imports::needed`]): their
    /// types are build output that isn't committed, unless its `compilerOptions.paths` map them to their committed
    /// sources, it references their projects, or a declared prepare step builds them. One that reads them from their sources needs nothing at any revision, where
    /// one that excludes the tests but needs a build fails until a prepare step is declared, so this outranks the tests.
    builds: Reverse<usize>,
    /// How few tests it includes, which may not compile with the package's own options.
    tests: Reverse<usize>,
    /// Whether it is a `tsconfig.json`, the one an editor reads.
    named: bool,
}

impl Rank {
    /// The rank of `config`, which covers `covered`, reaches `reached` of the package's entry points, leaves
    /// `unresolved` of its imports of itself unresolved and needs `builds` of the repository's other packages built.
    pub(super) fn of(config: &Tsconfig, covered: &[&String], reached: usize, unresolved: usize, builds: usize) -> Self {
        Self {
            reaches: reached > 0,
            unresolved: Reverse(unresolved),
            reached,
            builds: Reverse(builds),
            tests: Reverse(covered.iter().filter(|file| test(file)).count()),
            named: config.path.rsplit('/').next() == Some("tsconfig.json"),
        }
    }
}

/// What the program a proposal checks imports: the program its entry points start, read with one tsconfig.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Program {
    /// Its imports of the package by its own name that the tsconfig leaves unresolved.
    pub unresolved: BTreeSet<String>,
    /// Its other bare specifiers, which [`super::imports::needed`] reads for the repository's packages it needs built.
    pub bare: Vec<String>,
}

/// The program `config` checks from the entry points' `sources`: those sources and the package's files they import,
/// at most [`MOST_READ`] of them, read in the order they are reached. A file is reached through a relative import, a
/// bare specifier `config`'s `compilerOptions.paths` map to a committed file (among `listed`, every file Git lists:
/// those in directories detection skips by name, as `src/vendor`, are the compiler's as much as any), or an import of
/// the package itself whose manifest leads to a committed file, as the compiler tries them. An import of the package
/// itself counts as resolved only when one of those reaches a committed file, not merely because a pattern matches
/// it. Another package's files are read for none of its imports: its own name means something else there.
/// The extractor fails on an error only in a file that declares the API, which is in this program, so its tests and
/// scripts are no part of it.
pub(super) fn program<'a>(
    config: &Tsconfig,
    imports: &dyn Fn(&str) -> Rc<Imports>,
    listed: &BTreeSet<&str>,
    sources: impl IntoIterator<Item = &'a String>,
) -> Program {
    let mut queue: VecDeque<String> = sources.into_iter().cloned().collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut found = Program::default();
    while let Some(file) = queue.pop_front() {
        if seen.len() >= MOST_READ {
            break;
        }
        if !seen.insert(file.clone()) {
            continue;
        }
        let imported = imports(&file);
        let committed = |specifier: &str| config.mapped(specifier).into_iter().find(|file| listed.contains(file.as_str()));
        queue.extend(imported.relative.iter().cloned());
        for own in &imported.own {
            match committed(&own.specifier).or_else(|| own.committed.clone()) {
                Some(file) => queue.push_back(file),
                None => {
                    found.unresolved.insert(own.specifier.clone());
                }
            }
        }
        for specifier in &imported.bare {
            queue.extend(committed(specifier));
            found.bare.push(specifier.clone());
        }
    }
    found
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
    use crate::explore::typescript::imports::Own;
    use std::collections::BTreeMap;

    fn config(path: &str) -> Tsconfig {
        let mut config = Tsconfig::default();
        config.path = path.to_owned();
        config
    }

    #[test]
    fn reaching_more_entry_points_outranks_fewer_tests_and_the_name() {
        let tests = ["src/a.test.ts".to_owned()];
        let tested: Vec<&String> = tests.iter().collect();
        let broad = Rank::of(&config("tsconfig.json"), &tested, 2, 0, 0);
        let narrow = Rank::of(&config("tsconfig.build.json"), &[], 1, 0, 0);
        assert!(broad > narrow);
        // Reaching as many, the one with fewer tests, then `tsconfig.json`.
        assert!(Rank::of(&config("tsconfig.build.json"), &[], 2, 0, 0) > broad);
        assert!(Rank::of(&config("tsconfig.json"), &[], 1, 0, 0) > narrow);
    }

    #[test]
    fn leaving_fewer_self_imports_unresolved_outranks_reaching_more_and_fewer_tests() {
        let files = ["src/index.ts".to_owned(), "src/index.test.ts".to_owned()];
        let covered: Vec<&String> = files.iter().collect();
        let unmapped = Rank::of(&config("tsconfig.benchmark.json"), &covered[..1], 2, 1, 0);
        assert!(Rank::of(&config("tsconfig.json"), &covered, 1, 0, 0) > unmapped);
        // One that reaches no entry point never wins by resolving more.
        assert!(Rank::of(&config("tsconfig.json"), &[], 0, 0, 0) < unmapped);
    }

    #[test]
    fn needing_fewer_builds_outranks_fewer_tests_but_not_reaching_more_or_resolving_more() {
        let files = ["src/index.ts".to_owned(), "src/index.test.ts".to_owned()];
        let covered: Vec<&String> = files.iter().collect();
        let build = Rank::of(&config("tsconfig.build.json"), &covered[..1], 2, 0, 1);
        let mapped = Rank::of(&config("tsconfig.json"), &covered, 2, 0, 0);
        assert!(mapped > build);
        assert!(Rank::of(&config("tsconfig.json"), &covered, 1, 0, 0) < build);
        assert!(Rank::of(&config("tsconfig.json"), &covered, 2, 1, 0) < build);
    }

    #[test]
    fn a_tie_goes_to_the_path_that_sorts_first() {
        let rank = Rank::of(&config("b/tsconfig.json"), &[], 1, 0, 0);
        let chosen = best([(rank, config("b/tsconfig.json"), 'b'), (rank, config("a/tsconfig.json"), 'a')]);
        assert_eq!(
            chosen.map(|(config, worked)| (config.path, worked)),
            Some(("a/tsconfig.json".to_owned(), 'a'))
        );
        assert!(best(Vec::<(Rank, Tsconfig, ())>::new()).is_none());
    }

    fn own(specifier: &str, committed: Option<&str>) -> Own {
        Own {
            specifier: specifier.to_owned(),
            committed: committed.map(str::to_owned),
        }
    }

    #[test]
    fn a_program_is_what_the_entry_points_reach_and_only_committed_targets_resolve_its_self_imports() {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in [
            // Maps the package's own name back to its sources, to its build output, or not at all; each maps a local
            // alias to its sources.
            (
                "sources.json",
                r#"{"compilerOptions": {"paths": {"@acme/server/*": ["./src/*"], "@models/*": ["./src/models/*"]}}}"#,
            ),
            (
                "output.json",
                r#"{"compilerOptions": {"paths": {"@acme/server/*": ["./dist/*"], "@models/*": ["./src/models/*"]}}}"#,
            ),
            (
                "plain.json",
                r#"{"include": ["src/index.ts"], "compilerOptions": {"paths": {"@models/*": ["./src/models/*"]}}}"#,
            ),
        ] {
            std::fs::write(root.path().join(path), text).unwrap();
        }
        let imports = BTreeMap::from(
            [
                (
                    "src/index.ts",
                    Imports {
                        relative: vec!["src/internal.ts".to_owned()],
                        own: vec![own("@acme/server/shared", Some("src/shared.ts"))],
                        bare: vec!["@models/value".to_owned()],
                    },
                ),
                (
                    "src/internal.ts",
                    Imports {
                        own: vec![own("@acme/server/vendor", None)],
                        ..Imports::default()
                    },
                ),
                (
                    "src/vendor.ts",
                    Imports {
                        bare: vec!["@acme/core".to_owned()],
                        ..Imports::default()
                    },
                ),
                // Reached through the manifest's committed target and through a local alias.
                (
                    "src/shared.ts",
                    Imports {
                        bare: vec!["@acme/shared".to_owned()],
                        ..Imports::default()
                    },
                ),
                (
                    "src/models/value.ts",
                    Imports {
                        bare: vec!["@acme/models".to_owned()],
                        ..Imports::default()
                    },
                ),
                // A test the entry points don't import isn't in their program.
                (
                    "src/index.test.ts",
                    Imports {
                        own: vec![own("@acme/server/testing", None)],
                        bare: vec!["@acme/testing".to_owned()],
                        ..Imports::default()
                    },
                ),
            ]
            .map(|(file, imports)| (file.to_owned(), Rc::new(imports))),
        );
        let read = |file: &str| imports.get(file).cloned().unwrap_or_default();
        let listed = BTreeSet::from([
            "src/index.ts",
            "src/internal.ts",
            "src/vendor.ts",
            "src/shared.ts",
            "src/models/value.ts",
            "src/index.test.ts",
        ]);
        let entries = ["src/index.ts".to_owned()];
        let of = |path: &str| program(&Tsconfig::read(root.path(), path).unwrap(), &read, &listed, &entries);
        assert_eq!(of("sources.json").unresolved.len(), 0);
        assert_eq!(of("output.json").unresolved.len(), 1);
        // Though it includes only the entry point, the import its entry point's import writes is its program's.
        assert_eq!(of("plain.json").unresolved.len(), 1);
        // The other packages it imports are those of the files its program reaches, through each kind of import.
        let mut bare = of("sources.json").bare;
        bare.sort();
        assert_eq!(bare, ["@acme/core", "@acme/models", "@acme/shared", "@models/value"]);
        let mut bare = of("output.json").bare;
        bare.sort();
        assert_eq!(bare, ["@acme/models", "@acme/shared", "@models/value"]);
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
