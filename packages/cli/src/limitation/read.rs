//! Reading a saved extraction's limitations back: from its entries' words (`limitationEntries`), or, in a document saved
//! before it had entries, from its English (`limitations`), by how the CLI's English starts.

use serde_json::Value;

use super::SUPPLIED_OUTPUT;

/// How the English of [`SUPPLIED_OUTPUT`] starts, which a document saved before entries is read by.
const SUPPLIED_PREFIX: &str = "Supplied as extractor output";

/// The limitation saying `provenance`'s extraction was supplied as extractor output, in English, if it says so.
pub fn supplied_output(provenance: &Value) -> Option<&str> {
    match provenance["limitationEntries"].as_array() {
        Some(entries) => entries
            .iter()
            .find(|entry| {
                entry["words"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|word| word["id"] == SUPPLIED_OUTPUT)
            })
            .and_then(|entry| entry["message"].as_str()),
        None => provenance["limitations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find(|limitation| limitation.starts_with(SUPPLIED_PREFIX)),
    }
}
