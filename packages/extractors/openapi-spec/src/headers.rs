//! Response headers: each header a response declares is an attribute of the
//! declaration the response belongs to, `500 header X-Correlation-Id`
//! `required string`, so adding, removing or retyping one is a change. An
//! operation carries the headers of the responses it declares in place; a
//! shared response carries its own, so a header added to it shows once.
//! Descriptions are documentation, left out as elsewhere.

use crate::document::{Document, Shared, Specification};
use crate::media::media;
use crate::types::type_of;
use serde_json::Value;

/// The headers of the responses `operation` declares in place, each named for its status code.
pub fn of_operation(document: &Document, operation: &Value) -> Vec<(String, String)> {
    let responses = operation.get("responses").and_then(Value::as_object).into_iter().flatten();
    let mut headers = Vec::new();
    for (code, response) in responses.filter(|(code, _)| !code.starts_with("x-")) {
        if document.shared_name(response, Shared::Response).is_some() {
            continue;
        }
        if let Some(response) = document.resolve(response) {
            headers.extend(of_response(document, response, &format!("{code} ")));
        }
    }
    headers
}

/// The headers `response` declares, by name (`{prefix}header X-Rate-Limit`), sorted as HTTP compares names, without
/// case. `Content-Type` is left out: it is the media type's, which the response's content already says.
pub fn of_response(document: &Document, response: &Value, prefix: &str) -> Vec<(String, String)> {
    let mut declared: Vec<(&String, &Value)> = response
        .get("headers")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("content-type"))
        .collect();
    declared.sort_by_key(|(name, _)| (name.to_ascii_lowercase(), (*name).clone()));
    declared
        .into_iter()
        .map(|(name, header)| {
            let label = format!("{prefix}header {name}");
            // One that can't be read (another file's) is the name the last reference points at, as a schema's is.
            let value = match followed(document, header) {
                Ok(header) => document.within(&label, || text(document, header)),
                Err(reference) => document.schema_name(reference),
            };
            (label, value)
        })
        .collect()
}

/// `header` through its local `$ref`s, or the first reference that leads nowhere the document holds.
fn followed<'a>(document: &Document<'a>, header: &'a Value) -> Result<&'a Value, &'a str> {
    let mut current = header;
    for _ in 0..16 {
        let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
            return Ok(current);
        };
        current = document.pointer(reference).ok_or(reference)?;
    }
    // A cycle, which resolving notes: the header's own reference names it.
    let _ = document.resolve(header);
    Err(header.get("$ref").and_then(Value::as_str).unwrap_or_default())
}

/// A header as its value reads: its type, after `deprecated` and `required` when it is.
fn text(document: &Document, header: &Value) -> String {
    let kind = match (document.specification, header.get("content").and_then(Value::as_object)) {
        // Swagger 2.0 writes a header's type on the header itself.
        (Specification::Swagger2, _) => type_of(document, header, 1),
        // A header described by its content: its type with the media type, unless only JSON (`string (text/plain)`).
        (Specification::OpenApi3, Some(content)) => media(document, Some(content)),
        (Specification::OpenApi3, None) => header
            .get("schema")
            .map_or_else(|| "any".to_owned(), |schema| type_of(document, schema, 1)),
    };
    let mut text = String::new();
    if header.get("deprecated") == Some(&Value::Bool(true)) {
        text.push_str("deprecated ");
    }
    if header.get("required") == Some(&Value::Bool(true)) {
        text.push_str("required ");
    }
    text.push_str(&kind);
    text
}
