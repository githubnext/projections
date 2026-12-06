//! How long each proposal's extractor may run.

use serde_json::{Value, json};

/// Records on each candidate the timeout its definition would run with (`timeoutMs`).
pub(super) fn annotate(candidates: &mut [Value]) {
    for candidate in candidates {
        candidate["timeoutMs"] = json!(crate::runtime::timeout_ms(&candidate["definition"]));
    }
}

/// The note `explore` prints for a candidate's timeout: none for the static 30 s, which goes without saying, and the
/// minutes a toolchain gets, worth knowing before a sweep.
pub(super) fn note(candidate: &Value) -> Option<String> {
    let timeout = candidate["timeoutMs"].as_u64().filter(|timeout| *timeout > 30_000)?;
    Some(format!("may run {}", crate::runtime::timeout_text(timeout)))
}
