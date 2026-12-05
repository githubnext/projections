//! The document's operations, each an `operation` entity (a `webhook` for an
//! OpenAPI 3.1 webhook) whose signature reads like a function's: its
//! operationId, parameters and request body, then its responses.
//!
//! `listPets(query limit?: integer($int32) = 20) → 200: Pet[], default: Error`

use crate::document::Document;
use crate::messages::{body, parameter_text, parameters, responses};
use crate::{evidence, id_part, security};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A path item's operations, by the keys OpenAPI 3.x and Swagger 2.0 give them.
const METHODS: [&str; 8] = ["get", "put", "post", "delete", "options", "head", "patch", "trace"];

/// One operation: its path item's key and the method under it.
pub struct Operation<'a> {
    /// A path (`/pets/{petId}`) or, for a webhook, its name.
    pub key: &'a str,
    pub webhook: bool,
    pub method: &'a str,
    pub item: &'a Value,
    pub operation: &'a Value,
}

impl Operation<'_> {
    fn operation_id(&self) -> Option<&str> {
        self.operation
            .get("operationId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
    }

    /// `operation:listPets`, or `operation:GET /pets` without an operationId (or with one another operation shares).
    fn id(&self, unique: bool) -> String {
        let prefix = if self.webhook { "webhook" } else { "operation" };
        match self.operation_id().filter(|_| unique) {
            Some(operation_id) => format!("{prefix}:{}", id_part(operation_id)),
            None if self.webhook => format!("{prefix}:{} {}", id_part(self.key), self.method.to_uppercase()),
            None => format!("{prefix}:{} {}", self.method.to_uppercase(), self.key),
        }
    }

    fn label(&self) -> String {
        let method = self.method.to_uppercase();
        if self.webhook {
            format!("{method} {} (webhook)", self.key)
        } else {
            format!("{method} {}", self.key)
        }
    }
}

/// Every operation of the document's paths and webhooks.
pub fn operations(document: &Document, source: &str) -> Vec<Value> {
    let mut found = Vec::new();
    for (container, webhook) in [("paths", false), ("webhooks", true)] {
        for (key, item) in document.root.get(container).and_then(Value::as_object).into_iter().flatten() {
            if key.starts_with("x-") {
                continue;
            }
            let Some(item) = document.resolve(item) else { continue };
            for method in METHODS {
                if let Some(operation) = item.get(method).filter(|operation| operation.is_object()) {
                    found.push(Operation {
                        key,
                        webhook,
                        method,
                        item,
                        operation,
                    });
                }
            }
        }
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for operation in &found {
        if let Some(operation_id) = operation.operation_id() {
            *counts.entry(operation_id).or_default() += 1;
        }
    }
    for (operation_id, count) in &counts {
        if *count > 1 {
            document.note(format!(
                "operationId {operation_id} is used by {count} operations; they are identified by method and path instead"
            ));
        }
    }
    found
        .iter()
        .map(|operation| {
            let unique = operation.operation_id().is_none_or(|id| counts.get(id) == Some(&1));
            entity(document, operation, operation.id(unique), source)
        })
        .collect()
}

fn entity(document: &Document, operation: &Operation, id: String, source: &str) -> Value {
    let mut data = json!({
        "signature": signature(document, operation),
        "method": operation.method.to_uppercase(),
    });
    data[if operation.webhook { "webhook" } else { "path" }] = json!(operation.key);
    if let Some(operation_id) = operation.operation_id() {
        data["operationId"] = json!(operation_id);
    }
    if let Some(tags) = operation
        .operation
        .get("tags")
        .filter(|tags| tags.as_array().is_some_and(|tags| !tags.is_empty()))
    {
        data["tags"] = tags.clone();
    }
    if let Some(requirements) = security::requirements(document, operation.operation) {
        data["security"] = json!(requirements);
    }
    json!({
        "id": id,
        "kind": if operation.webhook { "webhook" } else { "operation" },
        "label": operation.label(),
        "confidence": "authoritative",
        "data": data,
        "evidence": evidence(source),
    })
}

/// `deprecated listPets(path petId: string, body: Pet) → 200: Pet, 404: Error`.
fn signature(document: &Document, operation: &Operation) -> String {
    let mut text = String::new();
    if operation.operation.get("deprecated") == Some(&Value::Bool(true)) {
        text.push_str("deprecated ");
    }
    text.push_str(operation.operation_id().unwrap_or_default());
    let parameters = parameters(document, operation);
    let mut inputs: Vec<String> = parameters
        .others
        .iter()
        .map(|(location, name, parameter)| parameter_text(document, location, name, parameter))
        .collect();
    inputs.extend(body(document, operation, &parameters));
    text.push_str(&format!("({})", inputs.join(", ")));
    let responses = responses(document, operation);
    if !responses.is_empty() {
        text.push_str(&format!(" → {}", responses.join(", ")));
    }
    text
}
