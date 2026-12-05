//! OpenAPI: the HTTP API a committed OpenAPI 3.x or Swagger 2.0 document
//! describes, read statically as `api/v0` declarations.
//!
//! Each operation is a declaration whose signature reads like a function's
//! (its parameters and request body, then its responses), each named schema a
//! type and each of its properties a member. Schemas a document references by
//! `$ref` read as their names, so a change to a shared schema shows once, on
//! that schema. Nothing runs and nothing is fetched: only the document itself,
//! at the examined revision, is read.

mod document;
mod messages;
mod operations;
mod schemas;
mod security;
mod text;
mod types;

pub use document::{Document, Specification};

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Trust, extraction, input, parse_json, parse_yaml, without_bom};
use serde_json::{Value, json};

pub const ID: &str = "openapi-spec";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "OpenAPI",
        description: "The operations, schemas and security schemes an OpenAPI 3.x or Swagger 2.0 document declares, read from the committed JSON or YAML",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: Access::Files,
        determinism: Determinism::Pure,
        inputs: json!({"document": "Path of the OpenAPI 3.x or Swagger 2.0 document, JSON or YAML"}),
        template_inputs: Some(json!({"document": "openapi.yaml"})),
        template_execution: None,
        // Explore keeps the files whose top level declares `openapi: 3.x` or `swagger: "2.0"`, and those named for it.
        detects: &[
            "**/openapi.json",
            "**/openapi.yaml",
            "**/openapi.yml",
            "**/swagger.json",
            "**/swagger.yaml",
            "**/swagger.yml",
            "**/*.json",
            "**/*.yaml",
            "**/*.yml",
        ],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

const LIMITATIONS: [&str; 4] = [
    "Only the document itself is read: a $ref to another file reads as the name it points at, and isn't followed.",
    "Documentation (summaries, descriptions, examples) and extensions (x-*) are left out, so changes to them don't show.",
    "Callbacks, links, response headers, servers and parameter serialization (style, explode) aren't described.",
    "Schemas read as their names where the document references them, and are written out where it declares them inline.",
];

/// The document's text as JSON: `.json` files are JSON, `.yaml` and `.yml`
/// YAML, and anything else whichever its first character says.
pub fn parse(path: &str, source: &str) -> Result<Value> {
    let source = without_bom(source);
    let lower = path.to_ascii_lowercase();
    let json = lower.ends_with(".json") || !(lower.ends_with(".yaml") || lower.ends_with(".yml")) && source.trim_start().starts_with('{');
    if json {
        parse_json(source).with_context(|| format!("{path} isn't valid JSON"))
    } else {
        parse_yaml(source, path)
    }
}

/// The `api/v0` extraction of the document `root`, read from `path`, and what reading it left out.
pub fn extract(root: &Value, path: &str) -> Result<(Value, Vec<String>)> {
    let document = Document::new(root, path)?;
    let mut entities = operations::operations(&document, path);
    let (schemas, relationships) = schemas::schemas(&document, path);
    entities.extend(schemas);
    entities.extend(security::schemes(&document, path));
    let info = |key: &str| root.pointer(&format!("/info/{key}")).cloned().unwrap_or(Value::Null);
    let specification = match document.specification {
        Specification::OpenApi3 => "OpenAPI",
        Specification::Swagger2 => "Swagger",
    };
    let metadata = json!({
        "document": path,
        "specification": specification,
        "specificationVersion": document.version,
        "title": info("title"),
        "version": info("version"),
        "limitations": LIMITATIONS,
    });
    Ok((extraction("api/v0", entities, relationships, Some(metadata)), document.notes()))
}

pub fn collect(cx: &Context) -> Result<Value> {
    let path = input(cx.definition(), "document", None)?;
    // A revision before the document was added (or after it was removed) has no API.
    if !cx.subject_exists(path)? {
        let metadata = json!({"document": path, "limitations": LIMITATIONS});
        return Ok(extraction("api/v0", vec![], vec![], Some(metadata)));
    }
    let root = parse(path, &cx.read_source(path)?)?;
    let (extraction, notes) = extract(&root, path)?;
    for note in notes {
        cx.diagnose(&note);
    }
    Ok(extraction)
}

/// An ID segment for a name: `%` and spaces percent-encoded, since a space
/// separates a schema from its properties in their IDs.
fn id_part(name: &str) -> String {
    name.replace('%', "%25").replace(' ', "%20")
}

/// Where every declaration comes from: the document.
fn evidence(source: &str) -> Value {
    json!([{"kind": "openapi", "source": source}])
}

#[cfg(test)]
mod tests;
