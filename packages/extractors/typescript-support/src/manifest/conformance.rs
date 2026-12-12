//! The cases in `conformance/`, run against the Rust statement of the rules. The Node helper's own
//! functions run them too (`test/manifest-conformance.test.ts`), so neither can change a rule without the other.

use serde::Deserialize;
use std::collections::BTreeSet;

use super::exports::{Branch, Manifest, Subpath, declared};
use super::types_versions::{TypesVersions, in_range, version};
use super::{alternatives, labels, patterns};

/// Each rule's cases, one file per rule.
const EXPORTS: &str = include_str!("../../conformance/exports.json");
const LABELS: &str = include_str!("../../conformance/labels.json");
const RANGES: &str = include_str!("../../conformance/ranges.json");
const TYPES_VERSIONS: &str = include_str!("../../conformance/types-versions.json");
const PATTERNS: &str = include_str!("../../conformance/patterns.json");
const ALTERNATIVES: &str = include_str!("../../conformance/alternatives.json");
const KEYS: &str = include_str!("../../conformance/keys.json");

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

#[derive(Deserialize)]
struct AlternativesCase {
    name: String,
    target: String,
    alternatives: Vec<String>,
}

#[derive(Deserialize)]
struct KeysCase {
    name: String,
    keys: Vec<String>,
    subpaths: Vec<(String, Option<String>)>,
}

/// The cases of the rule whose file's text is `text`.
fn cases<T: serde::de::DeserializeOwned>(text: &str) -> Vec<T> {
    serde_json::from_str::<Section<T>>(text).expect("a conformance file of cases").cases
}

#[test]
fn exports() {
    for case in cases::<ExportsCase>(EXPORTS) {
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
    for case in cases::<LabelsCase>(LABELS) {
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
    for case in cases::<RangeCase>(RANGES) {
        let at = version(&case.version).expect("a corpus version");
        assert_eq!(in_range(&case.range, at), case.matches, "{} at {}", case.range, case.version);
    }
}

#[test]
fn types_versions() {
    for case in cases::<TypesVersionsCase>(TYPES_VERSIONS) {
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
    for case in cases::<PatternsCase>(PATTERNS) {
        let found = patterns::expand(&case.subpath, &case.pattern, case.files.iter().map(String::as_str));
        assert_eq!(found, case.exposed, "patterns: {}", case.name);
    }
}

#[test]
fn alternatives_of_targets() {
    for case in cases::<AlternativesCase>(ALTERNATIVES) {
        assert_eq!(alternatives(&case.target), case.alternatives, "alternatives: {}", case.name);
    }
}

#[test]
fn keys() {
    for case in cases::<KeysCase>(KEYS) {
        for (subpath, expected) in &case.subpaths {
            let found = patterns::subpath_key(case.keys.iter().map(String::as_str), subpath);
            assert_eq!(found, expected.as_deref(), "keys: {}: {subpath}", case.name);
        }
    }
}
