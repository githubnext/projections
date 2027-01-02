//! The IDs a built-in gives what it draws, in any revision, which what a script adds never takes.

use serde_json::{Map, Value as Json};

/// The first of an entity's `id` and `previousIds` (its `fields`) that `built_in` says is an ID the built-in gives what
/// it draws, in this revision or another: a comparison would match what the script adds to what the built-in drew.
pub fn claimed(fields: &Map<String, Json>, built_in: impl Fn(&str) -> bool) -> Option<&str> {
    let previous = fields
        .get("previousIds")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_str);
    fields
        .get("id")
        .and_then(Json::as_str)
        .into_iter()
        .chain(previous)
        .find(|id| built_in(id))
}
