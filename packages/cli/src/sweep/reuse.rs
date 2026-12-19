//! What a sweep reuses from the latest sweep's kept results ([`super::results`]): the cells each projection still
//! needs swept, and which revisions those need extracted.

use super::{
    Cell, Change,
    results::{Results, Reuse, Why},
    sample::Sampling,
};
use crate::runtime::Prepared;

/// What a sweep found besides its rows and cells.
pub struct Swept {
    /// Each ready pure projection's definition digest, by ID, to keep its results by.
    pub digests: Vec<(String, String)>,
    /// What each ready projection reused, when there were results to reuse.
    pub reuse: Vec<Reuse>,
    /// What the sweep says once about the revisions it extracted: which couldn't install their own Node packages,
    /// and why.
    pub notes: Vec<String>,
}

/// Which cells a sweep still needs: per prepared projection, whether each change needs sweeping (its cell wasn't
/// reused).
pub(super) struct Plan {
    needed: Vec<Vec<bool>>,
    /// Per prepared projection, whether it samples each change, swept or reused.
    sampled: Vec<Vec<bool>>,
}

impl Plan {
    /// The plan for sweeping `changes` with `prepared`, each projection only the changes `sampling` samples for it,
    /// reporting each cell `results` still holds instead, change by change; and what each projection reused.
    pub(super) fn new(
        prepared: &[(String, Prepared)],
        changes: &[Change],
        results: Option<&Results>,
        sampling: Option<&Sampling>,
        on_cell: &(dyn Fn(Cell) + Sync),
    ) -> (Self, Vec<Reuse>) {
        let sampled = |id: &str, change: &Change| sampling.is_none_or(|sampling| sampling.includes(id, &change.after));
        let kept = |id: &str, definition: &Prepared, change: &Change| {
            results
                .filter(|_| pure(definition) && sampled(id, change))?
                .cell(id, &digest(definition), change)
        };
        for change in changes {
            for (id, definition) in prepared {
                if let Some(cell) = kept(id, definition, change) {
                    on_cell(Cell {
                        value: cell.clone(),
                        comparison: None,
                        reused: true,
                    });
                }
            }
        }
        let needed: Vec<Vec<bool>> = prepared
            .iter()
            .map(|(id, definition)| {
                changes
                    .iter()
                    .map(|change| sampled(id, change) && kept(id, definition, change).is_none())
                    .collect()
            })
            .collect();
        let reuse = results.map_or_else(Vec::new, |results| {
            prepared
                .iter()
                .zip(&needed)
                .map(|((id, definition), mine)| Reuse {
                    projection: id.clone(),
                    why: match crate::runtime::determinism(&definition.definition) {
                        projections_extractor_sdk::Determinism::Pure => results.why(id, &digest(definition)),
                        projections_extractor_sdk::Determinism::Environmental => Why::Environment,
                        projections_extractor_sdk::Determinism::Observed => Why::Observed,
                    },
                    reused: changes
                        .iter()
                        .zip(mine)
                        .filter(|(change, needed)| sampled(id, change) && !**needed)
                        .count(),
                    changes: sampling.map_or(changes.len(), |sampling| sampling.sampled(id, changes)),
                })
                .collect()
        });
        let samples = prepared
            .iter()
            .map(|(id, _)| changes.iter().map(|change| sampled(id, change)).collect())
            .collect();
        (Self { needed, sampled: samples }, reuse)
    }

    /// The changes some projection still needs swept, in order.
    pub(super) fn changes(&self, changes: &[Change]) -> Vec<Change> {
        changes
            .iter()
            .enumerate()
            .filter(|(index, _)| self.needed.iter().any(|mine| mine[*index]))
            .map(|(_, change)| change.clone())
            .collect()
    }

    /// The changes of `changes` the projection at `projection` samples, in order, those it reuses included.
    pub(super) fn sampled(&self, projection: usize, changes: &[Change]) -> Vec<Change> {
        changes
            .iter()
            .zip(&self.sampled[projection])
            .filter(|(_, sampled)| **sampled)
            .map(|(change, _)| change.clone())
            .collect()
    }

    /// Whether the projection at `projection` needs the change at `change` swept.
    pub(super) fn cell(&self, projection: usize, change: usize) -> bool {
        self.needed[projection][change]
    }

    /// Whether the projection at `projection` needs `commit` extracted: a change of `changes` it needs swept compares
    /// it.
    pub(super) fn needs(&self, projection: usize, changes: &[Change], commit: &str) -> bool {
        changes
            .iter()
            .zip(&self.needed[projection])
            .any(|(change, needed)| *needed && (change.before == commit || change.after == commit))
    }
}

/// Whether a projection's extractions depend only on the repository's files (and its definition), not on the
/// environment it runs in (its toolchain, variables or borrowed dependencies), which kept results don't record: only
/// a pure projection's results are kept and reused, as the persistent extraction cache keys only them by files alone.
/// An environmental one's extractions still come from that cache, keyed by the environment as well.
pub(super) fn pure(definition: &Prepared) -> bool {
    crate::runtime::determinism(&definition.definition) == projections_extractor_sdk::Determinism::Pure
}

/// What a pure projection's kept results are kept by: its definition's digest, which leaves `presentation` out, and the
/// version attributes there that decide which of its cells are `versionOnly` ([`super::versions`]).
pub(super) fn digest(definition: &Prepared) -> String {
    keyed(&definition.digest, &definition.definition)
}

/// A definition's `digest` keyed by its version attributes, written as a JSON array so that no list of names reads
/// as another (`["version,resolved"]` is not `["version", "resolved"]`).
pub(super) fn keyed(digest: &str, definition: &serde_json::Value) -> String {
    let attributes = super::versions::attributes(definition);
    if attributes.is_empty() {
        digest.to_owned()
    } else {
        format!("{digest} versionAttributes:{}", serde_json::Value::from(attributes))
    }
}
