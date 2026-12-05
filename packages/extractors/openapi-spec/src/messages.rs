//! What an operation takes and returns: its parameters and request body, and
//! its responses, each written as its signature writes them.

use crate::document::{Document, Shared, Specification};
use crate::operations::Operation;
use crate::types::{default, literal, member, quoted, type_of};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Where parameters sit in a signature: path, then query, header and cookie.
const LOCATIONS: [&str; 4] = ["path", "query", "header", "cookie"];

/// One located parameter: where it goes, its name, its definition (through any
/// `$ref`) and, when it is a shared one, the name an operation reads it as.
pub struct Located<'a> {
    pub location: String,
    pub name: String,
    pub parameter: &'a Value,
    pub shared: Option<String>,
}

/// An operation's parameters, the path item's and its own (which override
/// those with the same name and location), with Swagger's body and form
/// fields apart.
pub struct Parameters<'a> {
    /// Located parameters in signature order: by location, path parameters as the path names them, others by name.
    pub others: Vec<Located<'a>>,
    body: Option<Located<'a>>,
    form: Vec<Located<'a>>,
}

pub fn parameters<'a>(document: &Document<'a>, operation: &Operation<'a>) -> Parameters<'a> {
    let mut merged: BTreeMap<(String, String), Located<'a>> = BTreeMap::new();
    for list in [operation.item.get("parameters"), operation.operation.get("parameters")] {
        for parameter in list.and_then(Value::as_array).into_iter().flatten() {
            let shared = document.shared_name(parameter, Shared::Parameter);
            // A shared parameter that can't be read (another file's) is still named, apart from the others.
            let located = match (document.resolve(parameter), shared) {
                (Some(resolved), shared) => Located {
                    location: text(resolved, "in"),
                    name: text(resolved, "name"),
                    parameter: resolved,
                    shared,
                },
                (None, Some(shared)) => Located {
                    location: String::new(),
                    name: shared.clone(),
                    parameter,
                    shared: Some(shared),
                },
                (None, None) => continue,
            };
            merged.insert((located.location.clone(), located.name.clone()), located);
        }
    }
    let mut result = Parameters {
        others: vec![],
        body: None,
        form: vec![],
    };
    for (_, located) in merged {
        match located.location.as_str() {
            "body" => result.body = Some(located),
            "formData" => result.form.push(located),
            _ => result.others.push(located),
        }
    }
    let rank = |location: &str| LOCATIONS.iter().position(|known| *known == location).unwrap_or(LOCATIONS.len());
    let position = |name: &str| operation.key.find(&format!("{{{name}}}")).unwrap_or(usize::MAX);
    result.others.sort_by(|a, b| {
        rank(&a.location)
            .cmp(&rank(&b.location))
            .then_with(|| {
                if a.location == "path" {
                    position(&a.name).cmp(&position(&b.name))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| a.name.cmp(&b.name))
    });
    result
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// A parameter in an operation's signature: a shared one by its name (`limit`), others in full (see `parameter_text`).
pub fn located_text(document: &Document, located: &Located) -> String {
    match &located.shared {
        Some(name) => name.clone(),
        None => document.within(&located.name, || {
            parameter_text(document, &located.location, &located.name, located.parameter)
        }),
    }
}

/// `query limit?: integer(minimum: 1) = 20`. A path parameter is always required.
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

/// A shared parameter's signature, as an operation would write it in full:
/// `query limit?: integer = 20`, or a Swagger body parameter `body: Pet`.
pub fn shared_parameter(document: &Document, parameter: &Value) -> String {
    let location = text(parameter, "in");
    if location == "body" {
        let required = parameter.get("required") == Some(&Value::Bool(true));
        let consumes = listed(document, &Value::Null, "consumes");
        return format!(
            "body{}: {}",
            optional(required),
            with_media(swagger_body(document, parameter), &consumes)
        );
    }
    parameter_text(document, &location, &text(parameter, "name"), parameter)
}

/// A shared request body's signature: `body: NewPet (application/json, application/xml)`.
pub fn request_body_text(document: &Document, body: &Value) -> String {
    let required = body.get("required") == Some(&Value::Bool(true));
    let content = body.get("content").and_then(Value::as_object);
    format!("body{}: {}", optional(required), media(document, content))
}

/// A shared response's signature: its content's type, or `no content`.
pub fn response_text(document: &Document, response: &Value) -> String {
    described(document, response, &listed(document, &Value::Null, "produces")).unwrap_or_else(|| "no content".to_owned())
}

fn swagger_body(document: &Document, body: &Value) -> String {
    body.get("schema")
        .map_or_else(|| "any".to_owned(), |schema| type_of(document, schema, 1))
}

/// The schema of a parameter's first media type, for one described by `content`.
fn first_schema(content: Option<&Value>) -> Option<&Value> {
    let (_, first) = content?.as_object()?.iter().min_by_key(|(media, _)| *media)?;
    first.get("schema")
}

/// The request body as a parameter: `body: Pet`, `body?: { file: string } (multipart/form-data)`,
/// or a shared one by its name.
pub fn body(document: &Document, operation: &Operation, parameters: &Parameters) -> Option<String> {
    match document.specification {
        Specification::OpenApi3 => {
            let declared = operation.operation.get("requestBody")?;
            if let Some(name) = document.shared_name(declared, Shared::RequestBody) {
                return Some(name);
            }
            let body = document.resolve(declared)?;
            let required = body.get("required") == Some(&Value::Bool(true));
            let content = body.get("content").and_then(Value::as_object);
            Some(document.within("body", || format!("body{}: {}", optional(required), media(document, content))))
        }
        Specification::Swagger2 => {
            let consumes = listed(document, operation.operation, "consumes");
            if let Some(body) = &parameters.body {
                if let Some(name) = &body.shared {
                    return Some(name.clone());
                }
                let required = body.parameter.get("required") == Some(&Value::Bool(true));
                let schema = document.within("body", || swagger_body(document, body.parameter));
                return Some(format!("body{}: {}", optional(required), with_media(schema, &consumes)));
            }
            if parameters.form.is_empty() {
                return None;
            }
            let required = parameters
                .form
                .iter()
                .any(|field| field.parameter.get("required") == Some(&Value::Bool(true)));
            let fields: Vec<String> = parameters
                .form
                .iter()
                .map(|field| match &field.shared {
                    Some(name) => name.clone(),
                    None => document.within("body", || {
                        document.within(&field.name, || {
                            member(
                                document,
                                &field.name,
                                field.parameter,
                                field.parameter.get("required") == Some(&Value::Bool(true)),
                                1,
                            )
                        })
                    }),
                })
                .collect();
            let file = parameters
                .form
                .iter()
                .any(|field| field.parameter.get("type").and_then(Value::as_str) == Some("file"));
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

/// Responses by status code, `200: Pet`, `204`, numeric codes first, then
/// ranges (`5XX`), then `default`; a shared response by its name, `404: NotFound`.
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
            if let Some(name) = document.shared_name(response, Shared::Response) {
                return format!("{code}: {name}");
            }
            let Some(response) = document.resolve(response) else {
                return code.clone();
            };
            document
                .within(code, || described(document, response, &produces))
                .map_or_else(|| code.clone(), |described| format!("{code}: {described}"))
        })
        .collect()
}

/// What a response carries: its content's type, with the media types that carry it unless only JSON.
fn described(document: &Document, response: &Value, produces: &[String]) -> Option<String> {
    match document.specification {
        Specification::OpenApi3 => response
            .get("content")
            .and_then(Value::as_object)
            .filter(|content| !content.is_empty())
            .map(|content| media(document, Some(content))),
        Specification::Swagger2 => response
            .get("schema")
            .map(|schema| with_media(type_of(document, schema, 1), produces)),
    }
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
