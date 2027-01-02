//! An extraction's `epoch`, read from JSON ([`crate::epochs`]).

use crate::Failure;
use crate::fail;
use serde_json::Value;

/// An extraction's `epoch` field, at `path`: a positive integer, at most
/// [`crate::epochs::MAX_EPOCH`], however the JSON writes it (`2`, `2.0` or `2e0`,
/// as JSON Schema's `integer` allows).
pub(crate) fn read(value: &Value, path: &str) -> Result<u64, Failure> {
    // Through its decimal form rather than `as u64`: wasm2js can't compile the JavaScript Engine's float-to-integer
    // conversion. Only a whole, nonnegative number's form (Rust never writes an exponent) parses as a `u64`.
    let whole = |number: f64| number.to_string().parse().ok();
    value
        .as_u64()
        .or_else(|| value.as_f64().and_then(whole))
        .filter(|epoch| (1..=crate::epochs::MAX_EPOCH).contains(epoch))
        .ok_or_else(|| fail("invalid-epoch", path, "Expected an epoch: a positive integer"))
}

/// The epoch of the raw extraction at `path`: its `epoch`, or 1 when it has none.
pub(crate) fn of(extraction: &Value, path: &str) -> Result<u64, Failure> {
    extraction
        .get("epoch")
        .map_or(Ok(1), |epoch| read(epoch, &crate::pointer(path, "epoch")))
}
