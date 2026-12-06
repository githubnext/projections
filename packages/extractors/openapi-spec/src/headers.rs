//! Response headers: each header a response declares is an attribute of the
//! declaration the response belongs to, `500 header X-Correlation-Id`
//! `required string`, so adding, removing or retyping one is a change. An
//! operation carries the headers of the responses it declares in place; a
//! shared response carries its own, so a header added to it shows once.
//! Descriptions are documentation, left out as elsewhere.

use crate::document::{Document, Shared, Specification};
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
        .filter_map(|(name, header)| {
            let header = document.resolve(header)?;
            let label = format!("{prefix}header {name}");
            let value = document.within(&label, || text(document, header));
            Some((label, value))
        })
        .collect()
}

/// A header as its value reads: its type, after `deprecated` and `required` when it is.
fn text(document: &Document, header: &Value) -> String {
    let schema = match document.specification {
        // Swagger 2.0 writes a header's type on the header itself.
        Specification::Swagger2 => Some(header),
        Specification::OpenApi3 => header.get("schema").or_else(|| {
            let content = header.get("content")?.as_object()?;
            content.iter().min_by_key(|(media, _)| *media)?.1.get("schema")
        }),
    };
    let mut text = String::new();
    if header.get("deprecated") == Some(&Value::Bool(true)) {
        text.push_str("deprecated ");
    }
    if header.get("required") == Some(&Value::Bool(true)) {
        text.push_str("required ");
    }
    text.push_str(&schema.map_or_else(|| "any".to_owned(), |schema| type_of(document, schema, 1)));
    text
}
