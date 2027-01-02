//! Whether two extractions can be compared, and when not, what of them differs ([`Apart`]), which a `NOT_COMPARABLE`
//! error's `part` names so a consumer reads it rather than the message (decision 0234).

use projections_engine::Pairing;
use serde_json::Value;

/// What of two extractions differs so that they can't be compared, as a `NOT_COMPARABLE` error's `part` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apart {
    /// The engine couldn't pair them at all.
    Pairing,
    /// They are of different projections.
    Projection,
    /// They are of one projection, but of different definitions of it, or of its extractor's or comparator's sources.
    Definition,
    /// Their domain schemas differ.
    Schema,
}

impl Apart {
    /// Its name in a `NOT_COMPARABLE` error's `part`.
    pub fn name(self) -> &'static str {
        match self {
            Apart::Pairing => "pairing",
            Apart::Projection => "projection",
            Apart::Definition => "definition",
            Apart::Schema => "schema",
        }
    }
}

/// Why two extractions can't be compared: what differs ([`Apart`]), and the message that says so.
#[derive(Debug)]
pub struct NotComparable {
    pub part: Apart,
    message: String,
}

impl std::fmt::Display for NotComparable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for NotComparable {}

/// Explains why two extractions can't be compared, or `None` when they can:
/// the engine pairs them ([`projections_engine::pairing`]), and they must share
/// one domain schema.
pub fn pairing_mismatch(before: &Value, after: &Value) -> Option<NotComparable> {
    let (old, new) = (&before["provenance"], &after["provenance"]);
    let apart = |part: Apart, message: String| Some(NotComparable { part, message });
    let differ = |why: String| {
        apart(
            Apart::Definition,
            format!(
                "Compared extractions come from different projection definitions ({} and {}): {why}. Extract both revisions with one definition",
                old["definitionDigest"], new["definitionDigest"],
            ),
        )
    };
    match projections_engine::pairing(before, after) {
        Err(failure) => return apart(Apart::Pairing, format!("Compared extractions can't be paired: {}", failure[0])),
        Ok(Pairing::Same) => {}
        Ok(Pairing::Projection) => {
            return apart(
                Apart::Projection,
                format!(
                    "Compared extractions come from different projections ({} and {})",
                    before["projection"]["id"], after["projection"]["id"]
                ),
            );
        }
        Ok(Pairing::Definition(differing)) => {
            return differ(format!("the projection definition itself differs ({})", differing.join(", ")));
        }
        Ok(Pairing::Components) => return differ("the declared sources of the definition's extractor or comparator differ".into()),
    }
    if before["extraction"]["schema"] != after["extraction"]["schema"] {
        return apart(Apart::Schema, "Compared extractions must share one domain schema".into());
    }
    None
}
