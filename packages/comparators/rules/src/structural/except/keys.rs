//! Which violations an exception's match condition names.

use crate::structural::model::{Exception, Keys};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Whether an exception's match condition matches a violation's keys.
pub(super) fn matches(exception: &Exception, keys: &Value) -> bool {
    let text = |key: &str| keys.get(key).and_then(Value::as_str);
    match &exception.keys {
        Keys::Ends { from, to: Some(to) } => text("from") == Some(from) && text("to") == Some(to),
        Keys::Ends { from, to: None } => {
            text("from") == Some(from)
                && (if exception.max.is_some() {
                    keys.get("to").is_some()
                } else {
                    keys.get("to").is_none()
                })
        }
        Keys::Entity {
            entity,
            value: Some(value),
        } => text("entity") == Some(entity) && keys.get("value") == Some(value),
        Keys::Entity { entity, value: None } => text("entity") == Some(entity) && (exception.max.is_none() || keys.get("value").is_some()),
        Keys::Values(values) => keys.get("value").and_then(Value::as_array) == Some(values),
        Keys::Members(members) => keys
            .get("members")
            .and_then(Value::as_array)
            .is_some_and(|found| found.iter().filter_map(Value::as_str).eq(members.iter().map(String::as_str))),
    }
}

pub(super) fn subject_of(keys: &Keys) -> String {
    match keys {
        Keys::Ends { from, .. } => format!("`{from}`"),
        Keys::Entity { entity, .. } => format!("`{entity}`"),
        _ => "its subject".into(),
    }
}

/// An entry's keys with every ID the extraction declares renamed replaced by
/// its current ID, and the renames, when there are any.
pub(super) fn renamed(keys: &Keys, renames: &HashMap<String, String>) -> Option<(Keys, Map<String, Value>)> {
    let mut used = Map::new();
    let mut rename = |id: &String| -> String {
        match renames.get(id) {
            Some(current) => {
                used.insert(id.clone(), json!(current));
                current.clone()
            }
            None => id.clone(),
        }
    };
    let keys = match keys {
        Keys::Ends { from, to } => Keys::Ends {
            from: rename(from),
            to: to.as_ref().map(&mut rename),
        },
        Keys::Entity { entity, value } => Keys::Entity {
            entity: rename(entity),
            value: value.clone(),
        },
        Keys::Members(members) => {
            let mut members: Vec<String> = members.iter().map(&mut rename).collect();
            members.sort_by(|a, b| projections_engine::utf16_cmp(a, b));
            Keys::Members(members)
        }
        Keys::Values(_) => return None,
    };
    (!used.is_empty()).then_some((keys, used))
}
