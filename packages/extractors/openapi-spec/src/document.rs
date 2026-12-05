//! An OpenAPI 3.x or Swagger 2.0 document, read as JSON, and its local `$ref`s.

use anyhow::{Result, bail};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// `$ref`s followed one after another at most, so a cycle of references ends.
const MAX_HOPS: usize = 16;

/// Which specification a document follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Specification {
    /// Swagger 2.0: `definitions`, `securityDefinitions`, `in: body` parameters.
    Swagger2,
    /// OpenAPI 3.x: `components`, `requestBody`, `content` by media type.
    OpenApi3,
}

/// A parsed document and what reading it noticed: references it couldn't follow.
pub struct Document<'a> {
    pub root: &'a Value,
    pub specification: Specification,
    /// The declared version: `3.0.3`, `3.1.0` or `2.0`.
    pub version: String,
    notes: RefCell<BTreeSet<String>>,
}

impl<'a> Document<'a> {
    /// The document at `path`, failing when it isn't OpenAPI 3.x or Swagger 2.0.
    pub fn new(root: &'a Value, path: &str) -> Result<Self> {
        if !root.is_object() {
            bail!("{path} isn't an OpenAPI or Swagger document: its top level isn't an object");
        }
        let (specification, version) = match (root.get("openapi"), root.get("swagger")) {
            (Some(version), _) => (Specification::OpenApi3, version_text(version)),
            (None, Some(version)) => (Specification::Swagger2, version_text(version)),
            (None, None) => bail!("{path} isn't an OpenAPI or Swagger document: it has no top-level `openapi` or `swagger` version"),
        };
        let supported = match specification {
            Specification::OpenApi3 => version.starts_with("3."),
            Specification::Swagger2 => version == "2.0" || version == "2",
        };
        if !supported {
            bail!("{path} declares version {version}; openapi-spec reads OpenAPI 3.x and Swagger 2.0");
        }
        Ok(Self {
            root,
            specification,
            version,
            notes: RefCell::default(),
        })
    }

    /// Records something the extraction leaves out, reported once as a diagnostic.
    pub fn note(&self, text: String) {
        self.notes.borrow_mut().insert(text);
    }

    /// Everything noted, in order.
    pub fn notes(&self) -> Vec<String> {
        self.notes.borrow().iter().cloned().collect()
    }

    /// The value a local `$ref` (`#/components/schemas/Pet`) points at, if any.
    pub fn pointer(&self, reference: &str) -> Option<&'a Value> {
        let fragment = reference.strip_prefix('#')?;
        self.root.pointer(&percent_decoded(fragment))
    }

    /// `value`, or what its local `$ref`s lead to: a shared parameter, response,
    /// request body or path item. `None` when a reference leads nowhere.
    pub fn resolve(&self, value: &'a Value) -> Option<&'a Value> {
        let mut current = value;
        for _ in 0..MAX_HOPS {
            let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
                return Some(current);
            };
            match self.pointer(reference) {
                Some(target) => current = target,
                None => {
                    self.unresolved(reference);
                    return None;
                }
            }
        }
        self.note(format!("$ref chain through {} is a cycle; it isn't followed", reference_of(value)));
        None
    }

    fn unresolved(&self, reference: &str) {
        if reference.starts_with('#') {
            self.note(format!("$ref {reference} points at nothing in the document"));
        } else {
            self.note(format!("$ref {reference} names another file, which isn't read"));
        }
    }

    /// How a schema `$ref` reads in a type: the schema's name, `Pet`, for a
    /// component or definition; otherwise the pointer as written.
    pub fn schema_name(&self, reference: &str) -> String {
        let (file, fragment) = reference.split_once('#').unwrap_or((reference, ""));
        if !file.is_empty() {
            self.unresolved(reference);
            let last = fragment.rsplit('/').next().filter(|segment| !segment.is_empty());
            return last.map_or_else(|| file.rsplit('/').next().unwrap_or(file).to_owned(), token);
        }
        if self.pointer(reference).is_none() {
            self.unresolved(reference);
        }
        for prefix in ["/components/schemas/", "/definitions/"] {
            if let Some(name) = fragment.strip_prefix(prefix).filter(|name| !name.contains('/')) {
                return token(name);
            }
        }
        reference.to_owned()
    }
}

fn reference_of(value: &Value) -> &str {
    value.get("$ref").and_then(Value::as_str).unwrap_or_default()
}

/// A version as written: `3.0.3`, or YAML's unquoted `2.0`, a number.
fn version_text(version: &Value) -> String {
    match version {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => {
            let text = number.to_string();
            if text.contains('.') { text } else { format!("{text}.0") }
        }
        other => other.to_string(),
    }
}

/// One JSON pointer token, unescaped: `~1` is `/`, `~0` is `~`.
fn token(segment: &str) -> String {
    percent_decoded(segment).replace("~1", "/").replace("~0", "~")
}

/// A URI fragment with its `%XX` escapes decoded, as `$ref`s may encode a pointer.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escape {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_owned())
}
