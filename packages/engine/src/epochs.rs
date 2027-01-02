//! Epochs: an extractor raises its epoch when it starts reading code too
//! differently for its old and new output to be compared (decision 0237). Each
//! extraction records it (`epoch`, 1 when absent), and two epochs are never
//! compared: [`crate::pairing`] reports a pair of documents from different
//! epochs, and [`check`] refuses two extractions whose epochs differ, wherever a
//! comparison is made or checked. The JSON boundary reads the field
//! (`crate::parse::epoch`).

use crate::model::Extraction;
use crate::{Failure, fail};

/// The largest epoch: JavaScript's largest safe integer, so every host reads it exactly.
pub const MAX_EPOCH: u64 = (1 << 53) - 1;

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
