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

/// An extraction's `epoch` field, at `path`: a positive integer, at most [`MAX_EPOCH`], however the JSON writes it
/// (`2`, `2.0` or `2e0`, as JSON Schema's `integer` allows).
pub(crate) fn read(value: &Value, path: &str) -> Result<u64, Failure> {
    // Through its decimal form rather than `as u64`: wasm2js can't compile the JavaScript Engine's float-to-integer
    // conversion. Only a whole, nonnegative number's form (Rust never writes an exponent) parses as a `u64`.
    let whole = |number: f64| number.to_string().parse().ok();
    value
        .as_u64()
        .or_else(|| value.as_f64().and_then(whole))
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
/// epoch, the older reading, since an extractor's epoch only increases. `None`
/// when they don't differ: the sides compare as they are.
pub fn reextract(before: u64, after: u64) -> Option<&'static str> {
    match before.cmp(&after) {
        std::cmp::Ordering::Less => Some("before"),
        std::cmp::Ordering::Greater => Some("after"),
        std::cmp::Ordering::Equal => None,
    }
}

/// Refuses to compare `before` and `after` when different epochs of their
/// extractor read them.
pub fn check(before: &Extraction, after: &Extraction) -> Result<(), Failure> {
    let (old, new) = (before.epoch(), after.epoch());
    match explain(old, new) {
        Some(explanation) => Err(fail("epoch-mismatch", "/after/epoch", &explanation)),
        None => Ok(()),
    }
}

/// Why extractions of epochs `before` and `after` can't be compared, and which
/// side to extract again; `None` when the epochs agree.
pub fn explain(before: u64, after: u64) -> Option<String> {
    reextract(before, after).map(|side| {
        format!(
            "Different epochs of the extractor read the sides ({before} and {after}), which read code too differently to compare: extract the {side} side again with the other's extractor"
        )
    })
}
