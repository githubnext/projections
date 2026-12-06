//! Media types: the ones a type is carried in, written after it unless they
//! are only JSON (`Pet (application/json, application/xml)`).

use crate::document::Document;
use crate::types::{literal, type_of};
use serde_json::{Map, Value};

/// A shared body or response an operation refers to by `name`, with the media types the operation carries it in when
/// they aren't the document's (a Swagger operation's own `consumes` or `produces`), which the shared one is written with.
pub fn referenced(document: &Document, operation: &Value, key: &str, name: &str) -> String {
    let own = listed(document, operation, key);
    if own == listed(document, &Value::Null, key) {
        name.to_owned()
    } else {
        format!("{name} ({})", own.join(", "))
    }
}

/// A `content` map's types: one type for JSON alone, otherwise each type with
/// the media types that carry it, `Pet (application/json, application/xml)`.
pub fn media(document: &Document, content: Option<&Map<String, Value>>) -> String {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut entries: Vec<(&String, &Value)> = content.into_iter().flatten().collect();
    entries.sort_by_key(|(media, _)| *media);
    let several = entries.len() > 1;
    for (media, object) in entries {
        // Each media type's details are its own when there are several (`application/xml pattern`).
        let read = |schema| type_of(document, schema, 1);
        let schema = object.get("schema").map_or_else(
            || "any".to_owned(),
            |schema| {
                if several {
                    document.within(media, || read(schema))
                } else {
                    read(schema)
                }
            },
        );
        match groups.iter_mut().find(|(existing, _)| *existing == schema) {
            Some((_, types)) => types.push(media.clone()),
            None => groups.push((schema, vec![media.clone()])),
        }
    }
    if groups.is_empty() {
        return "any".to_owned();
    }
    groups
        .into_iter()
        .map(|(schema, types)| with_media(schema, &types))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A type and the media types that carry it, which go unsaid when they are only JSON.
pub fn with_media(schema: String, types: &[String]) -> String {
    if types.is_empty() || types == ["application/json"] {
        schema
    } else {
        format!("{schema} ({})", types.join(", "))
    }
}

/// A Swagger 2.0 operation's `consumes` or `produces`, else the document's, sorted.
pub fn listed(document: &Document, operation: &Value, key: &str) -> Vec<String> {
    let list = operation.get(key).or_else(|| document.root.get(key));
    let mut types: Vec<String> = list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| item.as_str().map_or_else(|| literal(item), str::to_owned))
        .collect();
    types.sort();
    types.dedup();
    types
}
