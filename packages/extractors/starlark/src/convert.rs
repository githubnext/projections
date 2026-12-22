//! Values between JSON and Starlark: what a script reads are plain dicts and lists, copies of the state, and what it
//! writes back is checked JSON.

use anyhow::{Result, anyhow};
use serde_json::Value as Json;
use starlark::values::dict::AllocDict;
use starlark::values::list::AllocList;
use starlark::values::none::NoneType;
use starlark::values::{Heap, Value};

/// `json` as a Starlark value: `null` is `None`, an object a dict (in its keys' order), an array a list.
pub fn to_starlark<'v>(heap: Heap<'v>, json: &Json) -> Value<'v> {
    match json {
        Json::Null => heap.alloc(NoneType),
        Json::Bool(value) => heap.alloc(*value),
        Json::Number(number) => number_value(heap, number),
        Json::String(text) => heap.alloc(text.as_str()),
        Json::Array(items) => heap.alloc(AllocList(items.iter().map(|item| to_starlark(heap, item)))),
        Json::Object(map) => heap.alloc(AllocDict(map.iter().map(|(key, value)| (key.as_str(), to_starlark(heap, value))))),
    }
}

/// A JSON number as a Starlark `int` when it's a whole number, else a `float`.
fn number_value<'v>(heap: Heap<'v>, number: &serde_json::Number) -> Value<'v> {
    if let Some(whole) = number.as_i64() {
        heap.alloc(whole)
    } else if let Some(whole) = number.as_u64() {
        heap.alloc(whole)
    } else {
        heap.alloc(number.as_f64().unwrap_or_default())
    }
}

/// `value` as JSON, failing, naming `what`, on a value JSON can't hold (a function, a dict with a non-string key).
pub fn to_json(value: Value<'_>, what: &str) -> Result<Json> {
    value
        .to_json_value()
        .map_err(|error| anyhow!("{what} must be JSON-shaped (None, bools, numbers, strings, lists and dicts with string keys): {error}"))
}
