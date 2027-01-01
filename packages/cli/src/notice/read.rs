//! Reading notices back from what a document or a command's output records: from their entries (`noticeEntries`), or,
//! in one written before it had entries, from their English (`notices`).

use super::Notice;
use serde_json::Value;

/// The notices `value` (a comparison, a batch result, a pull request's changed projection) records: its entries, else
/// its English alone.
pub fn entries_of(value: &Value) -> Vec<Notice> {
    match value["noticeEntries"].as_array() {
        Some(entries) => entries.iter().filter_map(Notice::from_entry).collect(),
        None => value["notices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(Notice::plain)
            .collect(),
    }
}

/// The English of the notices `value` records, as [`entries_of`] reads them, without copying their words.
pub fn english_of(value: &Value) -> Vec<String> {
    let english = match value["noticeEntries"].as_array() {
        Some(entries) => entries.iter().filter_map(|entry| entry["message"].as_str()).collect::<Vec<_>>(),
        None => value["notices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect(),
    };
    english.into_iter().map(str::to_owned).collect()
}
