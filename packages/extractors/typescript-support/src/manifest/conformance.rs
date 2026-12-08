//! The cases in `conformance/manifest.json`, run against the Rust statement of the rules. The Node helper's own
//! functions run them too (`test/manifest-conformance.test.ts`), so neither can change a rule without the other.

use serde::Deserialize;
use std::collections::BTreeSet;

use super::exports::{Branch, Manifest, Subpath, declared};
use super::types_versions::{TypesVersions, in_range, version};
use super::{labels, patterns};

const CORPUS: &str = include_str!("../../conformance/manifest.json");

#[derive(Deserialize)]
struct Corpus {
    exports: Section<ExportsCase>,
    labels: Section<LabelsCase>,
    ranges: Section<RangeCase>,
    #[serde(rename = "typesVersions")]
    types_versions: Section<TypesVersionsCase>,
    patterns: Section<PatternsCase>,
}

#[derive(Deserialize)]
struct Section<T> {
    cases: Vec<T>,
}

#[derive(Deserialize)]
struct ExportsCase {
    name: String,
    // Read in the order the corpus writes it, as a manifest is.
    manifest: Manifest,
    subpaths: Vec<ExpectedSubpath>,
}

#[derive(Deserialize)]
struct ExpectedSubpath {
    subpath: String,
    branches: Vec<ExpectedBranch>,
}

#[derive(Deserialize)]
struct ExpectedBranch {
    conditions: Vec<String>,
    targets: Vec<String>,
}

#[derive(Deserialize)]
struct LabelsCase {
    name: String,
    subpath: String,
    surfaces: Vec<Surface>,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Surface {
    conditions: Vec<String>,
    sources: Vec<String>,
}

#[derive(Deserialize, Debug, PartialEq)]
struct Entry {
    label: String,
    sources: Vec<String>,
}

#[derive(Deserialize)]
struct RangeCase {
    range: String,
    version: String,
    matches: bool,
}

#[derive(Deserialize)]
struct TypesVersionsCase {
    name: String,
    manifest: TypesVersions,
    version: String,
    subpath: String,
    targets: Vec<String>,
}

#[derive(Deserialize)]
struct PatternsCase {
    name: String,
    subpath: String,
    pattern: String,
    files: Vec<String>,
    exposed: Vec<(String, String)>,
}

fn corpus() -> Corpus {
    serde_json::from_str(CORPUS).expect("conformance/manifest.json is a corpus")
}

#[test]
fn exports() {
    for case in corpus().exports.cases {
        let expected: Vec<Subpath> = case
            .subpaths
            .into_iter()
            .map(|expected| Subpath {
                subpath: expected.subpath,
                branches: expected
                    .branches
                    .into_iter()
                    .map(|branch| Branch {
                        conditions: branch.conditions,
                        targets: branch.targets,
                    })
                    .collect(),
            })
            .collect();
        assert_eq!(declared(case.manifest), expected, "exports: {}", case.name);
    }
}

#[test]
fn labels_of_surfaces() {
    for case in corpus().labels.cases {
        let surfaces: Vec<(&[String], BTreeSet<&str>)> = case
            .surfaces
            .iter()
            .map(|surface| (surface.conditions.as_slice(), surface.sources.iter().map(String::as_str).collect()))
            .collect();
        let found: Vec<Entry> = labels(&case.subpath, &surfaces)
            .into_iter()
            .zip(&case.surfaces)
            .filter_map(|(label, surface)| {
                Some(Entry {
                    label: label?,
                    sources: surface.sources.clone(),
                })
            })
            .collect();
        assert_eq!(found, case.entries, "labels: {}", case.name);
    }
}

#[test]
fn ranges() {
    for case in corpus().ranges.cases {
        let at = version(&case.version).expect("a corpus version");
        assert_eq!(in_range(&case.range, at), case.matches, "{} at {}", case.range, case.version);
    }
}

#[test]
fn types_versions() {
    for case in corpus().types_versions.cases {
        let at = version(&case.version).expect("a corpus version");
        assert_eq!(
            case.manifest.targets(&case.subpath, at),
            case.targets,
            "typesVersions: {}",
            case.name
        );
    }
}

#[test]
fn patterns_expose() {
    for case in corpus().patterns.cases {
        let found = patterns::expand(&case.subpath, &case.pattern, case.files.iter().map(String::as_str));
        assert_eq!(found, case.exposed, "patterns: {}", case.name);
    }
}
