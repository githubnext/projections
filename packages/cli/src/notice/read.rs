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

/// The English of the notices `value` records, as [`entries_of`] reads them.
pub fn english_of(value: &Value) -> Vec<String> {
    entries_of(value).iter().map(|notice| notice.english().to_owned()).collect()
}
