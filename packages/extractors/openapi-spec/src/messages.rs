//! What an operation takes and returns: its parameters and request body, and
//! its responses, each written as its signature writes them.

use crate::document::{Document, Specification};
use crate::operations::Operation;
use crate::types::{default, literal, member, quoted, type_of};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Where parameters sit in a signature: path, then query, header and cookie.
const LOCATIONS: [&str; 4] = ["path", "query", "header", "cookie"];

/// An operation's parameters, the path item's and its own (which override
/// those with the same name and location), with Swagger's body and form
/// fields apart.
pub struct Parameters<'a> {
    /// Located parameters in signature order: by location, path parameters as the path names them, others by name.
    pub others: Vec<(&'a str, &'a str, &'a Value)>,
    body: Option<&'a Value>,
    form: Vec<(&'a str, &'a Value)>,
}

pub fn parameters<'a>(document: &Document<'a>, operation: &Operation<'a>) -> Parameters<'a> {
    let mut merged: BTreeMap<(&str, &str), &Value> = BTreeMap::new();
    for list in [operation.item.get("parameters"), operation.operation.get("parameters")] {
        for parameter in list.and_then(Value::as_array).into_iter().flatten() {
            let Some(parameter) = document.resolve(parameter) else { continue };
            let location = parameter.get("in").and_then(Value::as_str).unwrap_or_default();
            let name = parameter.get("name").and_then(Value::as_str).unwrap_or_default();
            merged.insert((location, name), parameter);
        }
    }
    let mut result = Parameters {
        others: vec![],
        body: None,
        form: vec![],
    };
    for ((location, name), parameter) in merged {
        match location {
            "body" => result.body = Some(parameter),
            "formData" => result.form.push((name, parameter)),
            _ => result.others.push((location, name, parameter)),
        }
    }
    let rank = |location: &str| LOCATIONS.iter().position(|known| *known == location).unwrap_or(LOCATIONS.len());
    let position = |name: &str| operation.key.find(&format!("{{{name}}}")).unwrap_or(usize::MAX);
    result.others.sort_by(|a, b| {
        rank(a.0)
            .cmp(&rank(b.0))
            .then_with(|| {
                if a.0 == "path" {
                    position(a.1).cmp(&position(b.1))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| a.1.cmp(b.1))
    });
    result
}

/// `query limit?: integer($int32) = 20`. A path parameter is always required.
pub fn parameter_text(document: &Document, location: &str, name: &str, parameter: &Value) -> String {
    let required = location == "path" || parameter.get("required") == Some(&Value::Bool(true));
    let mut text = String::new();
    if parameter.get("deprecated") == Some(&Value::Bool(true)) {
        text.push_str("deprecated ");
    }
    text.push_str(&format!("{location} {}{}: ", quoted(name), if required { "" } else { "?" }));
    let schema = match document.specification {
        Specification::OpenApi3 => parameter.get("schema").or_else(|| first_schema(parameter.get("content"))),
        // A Swagger 2.0 parameter states its type, format, items and default itself.
        Specification::Swagger2 => Some(parameter),
    };
    match schema {
        Some(schema) => {
            text.push_str(&type_of(document, schema, 1));
            text.push_str(&default(schema));
        }
        None => text.push_str("any"),
    }
    text
}

/// The schema of a parameter's first media type, for one described by `content`.
fn first_schema(content: Option<&Value>) -> Option<&Value> {
    let (_, first) = content?.as_object()?.iter().min_by_key(|(media, _)| *media)?;
    first.get("schema")
}

/// The request body as a parameter: `body: Pet`, `body?: { file: string($binary) } (multipart/form-data)`.
pub fn body(document: &Document, operation: &Operation, parameters: &Parameters) -> Option<String> {
    match document.specification {
        Specification::OpenApi3 => {
            let body = document.resolve(operation.operation.get("requestBody")?)?;
            let required = body.get("required") == Some(&Value::Bool(true));
            let content = body.get("content").and_then(Value::as_object);
            Some(format!("body{}: {}", optional(required), media(document, content)))
        }
        Specification::Swagger2 => {
            let consumes = listed(document, operation.operation, "consumes");
            if let Some(body) = parameters.body {
                let required = body.get("required") == Some(&Value::Bool(true));
                let schema = body
                    .get("schema")
                    .map_or_else(|| "any".to_owned(), |schema| type_of(document, schema, 1));
                return Some(format!("body{}: {}", optional(required), with_media(schema, &consumes)));
            }
            if parameters.form.is_empty() {
                return None;
            }
            let required = parameters
                .form
                .iter()
                .any(|(_, field)| field.get("required") == Some(&Value::Bool(true)));
            let fields: Vec<String> = parameters
                .form
                .iter()
                .map(|(name, field)| member(document, name, field, field.get("required") == Some(&Value::Bool(true)), 1))
                .collect();
            let file = parameters
                .form
                .iter()
                .any(|(_, field)| field.get("type").and_then(Value::as_str) == Some("file"));
            let multipart = file || consumes.iter().any(|media| media == "multipart/form-data");
            let media = if multipart {
                "multipart/form-data"
            } else {
                "application/x-www-form-urlencoded"
            };
            Some(format!("body{}: {{ {} }} ({media})", optional(required), fields.join(", ")))
        }
    }
}

fn optional(required: bool) -> &'static str {
    if required { "" } else { "?" }
}

/// Responses by status code, `200: Pet`, `204`, numeric codes first, then ranges (`5XX`), then `default`.
pub fn responses(document: &Document, operation: &Operation) -> Vec<String> {
    let Some(responses) = operation.operation.get("responses").and_then(Value::as_object) else {
        return vec![];
    };
    let produces = listed(document, operation.operation, "produces");
    let mut codes: Vec<(&String, &Value)> = responses.iter().filter(|(code, _)| !code.starts_with("x-")).collect();
    let rank = |code: &str| match code.parse::<u16>() {
        Ok(number) => (0, number, String::new()),
        Err(_) if code == "default" => (2, 0, String::new()),
        Err(_) => (1, 0, code.to_owned()),
    };
    codes.sort_by_key(|(code, _)| rank(code));
    codes
        .into_iter()
        .map(|(code, response)| {
            let Some(response) = document.resolve(response) else {
                return code.clone();
            };
            let described = match document.specification {
                Specification::OpenApi3 => response
                    .get("content")
                    .and_then(Value::as_object)
                    .filter(|content| !content.is_empty())
                    .map(|content| media(document, Some(content))),
                Specification::Swagger2 => response
                    .get("schema")
                    .map(|schema| with_media(type_of(document, schema, 1), &produces)),
            };
            described.map_or_else(|| code.clone(), |described| format!("{code}: {described}"))
        })
        .collect()
}

/// A `content` map's types: one type for JSON alone, otherwise each type with
/// the media types that carry it, `Pet (application/json, application/xml)`.
fn media(document: &Document, content: Option<&Map<String, Value>>) -> String {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut entries: Vec<(&String, &Value)> = content.into_iter().flatten().collect();
    entries.sort_by_key(|(media, _)| *media);
    for (media, object) in entries {
        let schema = object
            .get("schema")
            .map_or_else(|| "any".to_owned(), |schema| type_of(document, schema, 1));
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
fn with_media(schema: String, types: &[String]) -> String {
    if types.is_empty() || types == ["application/json"] {
        schema
    } else {
        format!("{schema} ({})", types.join(", "))
    }
}

/// A Swagger 2.0 operation's `consumes` or `produces`, else the document's, sorted.
fn listed(document: &Document, operation: &Value, key: &str) -> Vec<String> {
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
