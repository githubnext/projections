//! The document's shared parameters, request bodies and responses
//! (`components.parameters`, `components.requestBodies`,
//! `components.responses`, or Swagger's top-level `parameters` and
//! `responses`), each a declaration of its own: `parameter:limit`,
//! `request-body:NewPet`, `response:NotFound`. An operation reads one it
//! refers to as its name, as it does a schema, so a change to a shared
//! response shows once, on that response, not on every operation using it.

use crate::api::Declaration;
use crate::document::{Document, Shared};
use crate::media::{listed, with_media};
use crate::messages::{optional, parameter_text, request_body_text, response_text, swagger_body, text};
use crate::{attributes, headers, id_part};
use projections_extractor_sdk::json_pointer;
use serde_json::{Value, json};

pub fn shared<'a>(document: &Document<'a>, source: &str) -> Vec<Declaration<'a>> {
    let mut entities = Vec::new();
    for shared in Shared::ALL {
        let Some(pointer) = shared.pointer(document.specification) else {
            continue;
        };
        for (name, declared) in document.root.pointer(pointer).and_then(Value::as_object).into_iter().flatten() {
            document.take_details();
            // One that refers to another of its kind reads as that one's name, so a change to that one shows only there.
            let (signature, own, aliased) = match document.shared_name(declared, shared) {
                Some(name) => (name, declared, true),
                None => {
                    let Some(resolved) = document.resolve(declared) else { continue };
                    let signature = match shared {
                        Shared::Parameter => shared_parameter(document, resolved),
                        Shared::RequestBody => request_body_text(document, resolved),
                        Shared::Response => response_text(document, resolved),
                    };
                    (signature, resolved, false)
                }
            };
            // A response's own headers (not those of one it refers to, which shows them itself).
            let headers = match shared {
                Shared::Response if !aliased => headers::of_response(document, own, ""),
                _ => vec![],
            };
            let mut data = json!({"signature": signature});
            attributes::set(
                &mut data,
                attributes::attributes(None, headers, document.extensions(own), document.take_details()),
            );
            let entity = json!({
                "id": format!("{}:{}", shared.kind(), id_part(name)),
                "kind": shared.kind(),
                "label": name,
                "confidence": "authoritative",
                "data": data,
                "evidence": document.evidence(source, &format!("{pointer}{}", json_pointer(&[name]))),
            });
            entities.push(Declaration::of(entity, own));
        }
    }
    entities
}

/// A shared parameter's signature, as an operation would write it in full:
/// `query limit?: integer = 20`, or a Swagger body parameter `body: Pet`.
fn shared_parameter(document: &Document, parameter: &Value) -> String {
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
