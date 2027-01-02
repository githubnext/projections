//! Epochs: an extractor raises its epoch when it starts reading code too
//! differently for its old and new output to be compared (decision 0237). Each
//! extraction records it (`epoch`, 1 when absent), and two epochs are never
//! compared: [`crate::pairing`] reports a pair of documents from different
//! epochs, and [`check`] refuses two extractions whose epochs differ, wherever a
//! comparison is made or checked.

use crate::model::Extraction;
use crate::{Failure, fail};
use serde_json::Value;

/// The largest epoch: JavaScript's largest safe integer, so every host reads it exactly.
pub const MAX_EPOCH: u64 = (1 << 53) - 1;

/// An extraction's `epoch` field, at `path`: a positive integer, at most [`MAX_EPOCH`].
pub(crate) fn read(value: &Value, path: &str) -> Result<u64, Failure> {
    value
        .as_u64()
        .filter(|epoch| (1..=MAX_EPOCH).contains(epoch))
        .ok_or_else(|| fail("invalid-epoch", path, "Expected an epoch: a positive integer"))
}

/// The epoch of the raw extraction at `path`: its `epoch`, or 1 when it has none.
pub(crate) fn of(extraction: &Value, path: &str) -> Result<u64, Failure> {
    extraction
        .get("epoch")
        .map_or(Ok(1), |epoch| read(epoch, &crate::pointer(path, "epoch")))
}

/// The side to extract again when two epochs differ: the one with the lower
/// epoch, the older reading, since an extractor's epoch only increases.
pub fn reextract(before: u64, after: u64) -> &'static str {
    if before < after { "before" } else { "after" }
}

/// Refuses to compare `before` and `after` when different epochs of their
/// extractor read them.
pub fn check(before: &Extraction, after: &Extraction) -> Result<(), Failure> {
    let (old, new) = (before.epoch(), after.epoch());
    if old == new {
        return Ok(());
    }
    Err(fail(
        "epoch-mismatch",
        "/after/epoch",
        &format!(
            "Different epochs of the extractor read the sides ({old} and {new}), which can't be compared: extract the {} side again with the other's extractor",
            reextract(old, new)
        ),
    ))
}
