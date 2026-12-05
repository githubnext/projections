//! The document's shared parameters, request bodies and responses
//! (`components.parameters`, `components.requestBodies`,
//! `components.responses`, or Swagger's top-level `parameters` and
//! `responses`), each a declaration of its own: `parameter:limit`,
//! `request-body:NewPet`, `response:NotFound`. An operation reads one it
//! refers to as its name, as it does a schema, so a change to a shared
//! response shows once, on that response, not on every operation using it.

use crate::document::{Document, Shared};
use crate::messages::{request_body_text, response_text, shared_parameter};
use crate::{attributes, evidence, id_part};
use serde_json::{Value, json};

pub fn shared(document: &Document, source: &str) -> Vec<Value> {
    let mut entities = Vec::new();
    for shared in Shared::ALL {
        let Some(pointer) = shared.pointer(document.specification) else {
            continue;
        };
        for (name, declared) in document.root.pointer(pointer).and_then(Value::as_object).into_iter().flatten() {
            let Some(resolved) = document.resolve(declared) else { continue };
            document.take_details();
            let signature = match shared {
                Shared::Parameter => shared_parameter(document, resolved),
                Shared::RequestBody => request_body_text(document, resolved),
                Shared::Response => response_text(document, resolved),
            };
            let mut data = json!({"signature": signature});
            attributes::set(
                &mut data,
                attributes::attributes(None, document.extensions(resolved), document.take_details()),
            );
            entities.push(json!({
                "id": format!("{}:{}", shared.kind(), id_part(name)),
                "kind": shared.kind(),
                "label": name,
                "confidence": "authoritative",
                "data": data,
                "evidence": evidence(source),
            }));
        }
    }
    entities
}
