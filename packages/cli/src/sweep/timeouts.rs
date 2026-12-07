//! Stopping on timeouts: in a sweep that stops on them, a projection whose
//! extractor timed out on [`CONSECUTIVE_TIMEOUTS`] consecutive revisions has
//! its remaining revisions skipped, and its row reported again, as
//! `timedOut`, when the sweep ends.

use super::CONSECUTIVE_TIMEOUTS;
use crate::runtime::Prepared;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Mutex,
};

/// Each projection's timeouts in one sweep.
pub(super) struct Timeouts {
    /// Whether a projection that keeps timing out has its other revisions skipped.
    enabled: bool,
    /// Each projection's timeouts, by projection.
    projections: Mutex<HashMap<String, Projection>>,
}

/// One projection's timeouts in a sweep that stops on them.
#[derive(Default)]
struct Projection {
    /// The revisions, by index, its extraction timed out on.
    revisions: BTreeSet<usize>,
    /// Why it first timed out.
    first: Option<String>,
    /// Whether it timed out on [`CONSECUTIVE_TIMEOUTS`] consecutive revisions, so the rest are skipped.
    stopped: bool,
    /// Revisions skipped once it stopped.
    skipped: BTreeSet<String>,
}

impl Timeouts {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            projections: Mutex::new(HashMap::new()),
        }
    }

    /// Records that `id` failed to extract the `index`th of its revisions with
    /// `error`, described by `failure`, stopping it if its extractor timed out
    /// and that makes [`CONSECUTIVE_TIMEOUTS`] consecutive revisions.
    pub(super) fn failed(&self, id: &str, index: usize, error: &anyhow::Error, failure: &Value) {
        if !self.enabled || !extractor_timed_out(error) {
            return;
        }
        let mut projections = self.projections.lock().unwrap();
        let projection = projections.entry(id.to_owned()).or_default();
        projection.revisions.insert(index);
        projection
            .first
            .get_or_insert_with(|| failure["error"].as_str().unwrap_or_default().to_owned());
        projection.stopped |= consecutive(&projection.revisions, index) >= CONSECUTIVE_TIMEOUTS;
    }

    /// The failure to record for `id` at `commit` when `id` stopped on
    /// timeouts, counting `commit` as skipped; `None` when it didn't stop.
    pub(super) fn skip(&self, id: &str, commit: &str) -> Option<Value> {
        let mut projections = self.projections.lock().unwrap();
        let projection = projections.get_mut(id).filter(|projection| projection.stopped)?;
        projection.skipped.insert(commit.to_owned());
        let error = format!("Skipped: it timed out on {CONSECUTIVE_TIMEOUTS} consecutive revisions before this one");
        Some(json!({"error": error, "skipped": true}))
    }

    /// Reports the row of each projection that stopped on timeouts again, as `timedOut`.
    pub(super) fn report(&self, prepared: &[(String, Prepared)], on_row: &(dyn Fn(Value) + Sync)) {
        let projections = self.projections.lock().unwrap();
        for (id, definition) in prepared {
            let Some(projection) = projections.get(id).filter(|projection| projection.stopped) else {
                continue;
            };
            let skipped = projection.skipped.len();
            on_row(json!({
                "projection": id, "status": "timedOut",
                "requiresTrust": crate::extractors::requires_trust(&definition.definition),
                "timeouts": projection.revisions.len(), "skipped": skipped,
                "error": format!(
                    "It timed out on {CONSECUTIVE_TIMEOUTS} consecutive revisions, so its other {skipped} {} skipped. The first: {}",
                    if skipped == 1 { "was" } else { "were" },
                    projection.first.as_deref().unwrap_or_default()
                ),
            }));
        }
    }
}

/// Records `row` in `rows`, replacing an earlier row for its projection: a
/// projection that stopped on timeouts is reported again, as `timedOut`.
pub fn keep_row(rows: &Mutex<Vec<Value>>, row: Value) {
    let mut rows = rows.lock().unwrap();
    rows.retain(|kept| kept["projection"] != row["projection"]);
    rows.push(row);
}

/// Warns on stderr of each projection in `rows` that stopped on timeouts.
pub fn warn_timed_out(rows: &[Value]) {
    for row in rows.iter().filter(|row| row["status"] == "timedOut") {
        eprintln!(
            "projections: warning: {} timed out on {CONSECUTIVE_TIMEOUTS} consecutive revisions, so the sweep skipped its other {}: raise its execution.timeoutMs to sweep it",
            row["projection"].as_str().unwrap_or_default(),
            row["skipped"]
        );
    }
}

/// Whether an extraction failed because its extractor ran past its
/// `execution.timeoutMs`, not because Git, which has its own deadline, did
/// while materializing the revision.
pub(super) fn extractor_timed_out(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<crate::runtime::ProcessFailure>())
        .any(|failure| failure.timed_out() && !failure.is_git())
}

/// Why a change failed when either of its revisions did: the first failure,
/// marked `skipped` when either revision was skipped (workers finish
/// revisions out of order, so one side can time out and the other be skipped).
pub(super) fn either(before: Option<Value>, after: Option<Value>) -> Value {
    let skipped = [&before, &after]
        .into_iter()
        .any(|failure| failure.as_ref().is_some_and(|failure| failure["skipped"] == true));
    let mut failure = before.or(after).unwrap_or_else(|| json!({"error": "Not extracted"}));
    if skipped {
        failure["skipped"] = json!(true);
    }
    failure
}

/// How many consecutive revisions in `revisions` run through `index`.
pub(super) fn consecutive(revisions: &BTreeSet<usize>, index: usize) -> usize {
    if !revisions.contains(&index) {
        return 0;
    }
    let before = (1..=index).take_while(|step| revisions.contains(&(index - step))).count();
    let after = (1..).take_while(|step| revisions.contains(&(index + step))).count();
    before + 1 + after
}
