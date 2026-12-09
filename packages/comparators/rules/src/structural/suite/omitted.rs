//! A case's extraction as extractors write it: many leave out a `data` field
//! whose list or object is empty (`openapi-spec`'s `attributes` and `tags`,
//! `terraform-modules`' `values`), so a rule that reads `item.data.tags` must
//! hold whether the field is `[]` or absent. A case written with `[]` would
//! otherwise pass while the same rule errors with "No such key" on the real
//! extraction, so rule tests evaluate each such case both ways.

use serde_json::Value;

/// How many omitted fields a failure names before counting the rest, so a case
/// with many items stays one readable line.
const NAMED_FIELDS: usize = 3;

/// The extraction with every empty list or object directly in an item's
/// `data` left out, and those fields, each named with its item
/// (`` `data.tags` of `operation:list` ``); `None` when it has none.
pub fn omitting_empty(extraction: &Value) -> Option<(Value, Vec<String>)> {
    let mut omitted = extraction.clone();
    let mut fields = Vec::new();
    for collection in ["entities", "relationships"] {
        for item in omitted[collection].as_array_mut().into_iter().flatten() {
            let name = item_name(item);
            let Some(data) = item.get_mut("data").and_then(Value::as_object_mut) else {
                continue;
            };
            data.retain(|key, value| {
                let keep = !is_empty_collection(value);
                if !keep {
                    fields.push(format!("`data.{key}` of {name}"));
                }
                keep
            });
        }
    }
    (!fields.is_empty()).then_some((omitted, fields))
}

fn is_empty_collection(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
        _ => false,
    }
}

/// An entity by its ID, a relationship by its ends.
fn item_name(item: &Value) -> String {
    match item["id"].as_str() {
        Some(id) => format!("`{id}`"),
        None => format!(
            "`{}` → `{}`",
            item["from"].as_str().unwrap_or_default(),
            item["to"].as_str().unwrap_or_default()
        ),
    }
}

/// The omitted fields for a message: the first [`NAMED_FIELDS`], then how many more.
pub fn describe(fields: &[String]) -> String {
    let named = fields.iter().take(NAMED_FIELDS).cloned().collect::<Vec<_>>().join(", ");
    match fields.len().saturating_sub(NAMED_FIELDS) {
        0 => named,
        rest => format!("{named} and {rest} more"),
    }
}
