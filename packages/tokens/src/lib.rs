//! Estimates how many tokens a language model counts in a text, without shipping
//! a tokenizer: a tokenizer's vocabulary is megabytes, and every model family has
//! its own. Instead the text is split the way byte-pair tokenizers split it
//! before they look anything up ([`pieces`]), and each piece costs what pieces
//! of its class and length cost on average, per family, in a small fitted table
//! ([`weights`]). The result is an estimate with an honest range, `low` to
//! `high`, which the family's measured error sets.
//!
//! Estimators are versioned, and a version never changes: each is one weight
//! table, `weights/<version>.json`, with the pre-tokenizer it names, so an
//! estimate pinned to a version reproduces exactly in every release. A
//! recalibration is a new version, shipped beside the old ones.
//!
//! This crate is the reference implementation; the TypeScript, Python and Go
//! extractor SDKs port it, and `packages/schemas/fixtures/token-estimates.json`
//! holds every port to the same answers. `docs/design/token-estimates.md`
//! records how well each version's families fit.

pub mod classes;
pub mod pieces;
pub mod weights;

pub use pieces::{Piece, Table, Term};
pub use weights::{Bounds, Family, Lexicon, Weights};

use std::fmt;
use std::sync::OnceLock;

/// Costs are written in thousandths of a token.
pub const MILLI_PER_TOKEN: u64 = 1000;
/// Ranges are written per mille of the estimate.
pub const PER_MILLE: u64 = 1000;

/// Every version this crate ships and its weight table, oldest first. Never edit a shipped table: add a version.
/// `tests/versions.rs` pins each table's digest.
pub const VERSIONS: &[(&str, &str)] = &[("1", include_str!("../weights/1.json"))];

/// The newest version: what ad-hoc estimates use and new definitions are written with.
pub fn latest() -> &'static str {
    VERSIONS[VERSIONS.len() - 1].0
}

/// The versions, oldest first.
pub fn versions() -> impl Iterator<Item = &'static str> {
    VERSIONS.iter().map(|(version, _)| *version)
}

/// An estimate, the range a real count is expected to fall in, and what made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub estimate: u64,
    pub low: u64,
    pub high: u64,
    /// The estimator's version.
    pub estimator: &'static str,
    /// The family estimated for.
    pub family: &'static str,
}

/// An estimator or family that doesn't exist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokensError {
    UnknownEstimator(String),
    UnknownFamily { estimator: &'static str, family: String },
}

impl fmt::Display for TokensError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokensError::UnknownEstimator(version) => {
                let known: Vec<&str> = versions().collect();
                write!(f, "unknown token estimator {version:?}; expected one of {}", known.join(", "))
            }
            TokensError::UnknownFamily {
                estimator: version,
                family,
            } => {
                let known = &estimator(version).expect("a known estimator").order;
                write!(
                    f,
                    "unknown token family {family:?} in estimator {version}; expected one of {}",
                    known.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for TokensError {}

/// The weight table of a version.
pub fn estimator(version: &str) -> Result<&'static Weights, TokensError> {
    static TABLES: OnceLock<Vec<Weights>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        VERSIONS
            .iter()
            .map(|(version, text)| Weights::parse(text).unwrap_or_else(|error| panic!("weights/{version}.json: {error}")))
            .collect()
    });
    let index = VERSIONS.iter().position(|(v, _)| *v == version);
    index
        .map(|i| &tables[i])
        .ok_or_else(|| TokensError::UnknownEstimator(version.to_owned()))
}

/// Estimates a text's tokens with a version's estimator, for a family or the version's default one.
pub fn estimate(text: &str, version: &str, family: Option<&str>) -> Result<Estimate, TokensError> {
    estimator(version)?.estimate(text, family)
}

impl Weights {
    /// Splits a text into the pieces an estimate costs.
    pub fn pieces<'a>(&self, text: &'a str) -> Vec<Piece<'a>> {
        pieces::pieces(text, &self.lexicon)
    }

    /// The family's column, by name or the default one.
    pub fn family(&self, family: Option<&str>) -> Result<&Family, TokensError> {
        let name = family.unwrap_or(&self.default_family);
        let unknown = || TokensError::UnknownFamily {
            estimator: self.static_version(),
            family: name.to_owned(),
        };
        self.families.get(name).ok_or_else(unknown)
    }

    /// Estimates a text's tokens: the pieces' costs summed and rounded to the nearest token, and the range: the one
    /// the family's measured error allows, or from the lowest to the highest end of the ranges of the families it
    /// spans. A text with anything in it is at least one token, at either end of its range.
    pub fn estimate(&'static self, text: &str, family: Option<&str>) -> Result<Estimate, TokensError> {
        let column = self.family(family)?;
        let pieces = self.pieces(text);
        let estimate = rounded(&pieces, column, text.is_empty());
        let (low, high) = match &column.bounds {
            Bounds::Range { low, high } => scaled_range(estimate, *low, *high),
            Bounds::Spans(spanned) => spanned
                .iter()
                .map(|name| &self.families[name])
                .map(|spanned| match spanned.bounds {
                    Bounds::Range { low, high } => scaled_range(rounded(&pieces, spanned, text.is_empty()), low, high),
                    Bounds::Spans(_) => unreachable!("Weights::parse lets a family span only families with ranges"),
                })
                .fold((u64::MAX, 0), |(low, high), (l, h)| (low.min(l), high.max(h))),
        };
        Ok(Estimate {
            estimate,
            low,
            high,
            estimator: &self.estimator,
            family: &column.name,
        })
    }

    /// The version, as the `'static` string [`VERSIONS`] holds.
    fn static_version(&self) -> &'static str {
        versions().find(|v| *v == self.estimator).expect("every table is a shipped version")
    }
}

/// The pieces' costs in a column, summed and rounded to the nearest token; at least one unless the text is empty.
fn rounded(pieces: &[Piece<'_>], family: &Family, empty: bool) -> u64 {
    let milli: u64 = pieces
        .iter()
        .flat_map(|piece| piece.terms.as_slice().iter())
        .map(|term| family.costs(term.table).cost(term.length))
        .sum();
    let rounded = (milli + MILLI_PER_TOKEN / 2) / MILLI_PER_TOKEN;
    if empty { 0 } else { rounded.max(1) }
}

/// A measured range around an estimate, per mille: the low end rounded down but at least one token for any text, the
/// high end rounded up.
fn scaled_range(estimate: u64, low: u64, high: u64) -> (u64, u64) {
    (
        (estimate * low / PER_MILLE).max(estimate.min(1)),
        (estimate * high).div_ceil(PER_MILLE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_estimator_or_family_names_the_known_ones() {
        let error = estimate("x", "0", None).unwrap_err();
        assert_eq!(error.to_string(), "unknown token estimator \"0\"; expected one of 1");
        let error = estimate("x", "1", Some("gpt2")).unwrap_err();
        assert_eq!(
            error.to_string(),
            "unknown token family \"gpt2\" in estimator 1; expected one of cl100k, claude, gemini, o200k, typical"
        );
    }

    #[test]
    fn a_spanning_family_ranges_from_the_lowest_to_the_highest_end_of_its_families() {
        let text = "Estimates come with a range, from the lowest count to expect to the highest.";
        let table = estimator("1").unwrap();
        let Bounds::Spans(spanned) = &table.family(None).unwrap().bounds else {
            panic!("typical spans")
        };
        let ends: Vec<Estimate> = spanned.iter().map(|f| table.estimate(text, Some(f)).unwrap()).collect();
        let typical = table.estimate(text, None).unwrap();
        assert_eq!(typical.family, "typical");
        assert_eq!(typical.low, ends.iter().map(|e| e.low).min().unwrap());
        assert_eq!(typical.high, ends.iter().map(|e| e.high).max().unwrap());
    }

    #[test]
    fn any_text_is_at_least_one_token_and_nothing_is_none() {
        let empty = estimate("", "1", None).unwrap();
        assert_eq!((empty.estimate, empty.low, empty.high), (0, 0, 0));
        let one = estimate("a", "1", Some("o200k")).unwrap();
        assert!(one.estimate >= 1 && one.low >= 1);
    }
}
