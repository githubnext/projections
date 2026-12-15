//! Security: the schemes a document declares, each a `security-scheme` entity,
//! and the requirements each operation is under.

use crate::api::Declaration;
use crate::document::{Document, Specification};
use crate::{attributes, id_part};
use projections_extractor_sdk::json_pointer;
use serde_json::{Map, Value, json};

/// Every security scheme: `components.securitySchemes`, or Swagger's `securityDefinitions`.
pub fn schemes<'a>(document: &Document<'a>, source: &str) -> Vec<Declaration<'a>> {
    let at: &[&str] = match document.specification {
        Specification::OpenApi3 => &["components", "securitySchemes"],
        Specification::Swagger2 => &["securityDefinitions"],
    };
    document
        .root
        .pointer(&json_pointer(at))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, scheme)| {
            let scheme = document.resolve(scheme)?;
            let mut data = json!({"signature": signature(scheme)});
            attributes::set(&mut data, attributes::attributes(None, vec![], document.extensions(scheme), vec![]));
            let entity = json!({
                "id": format!("security:{}", id_part(name)),
                "kind": "security-scheme",
                "label": name,
                "confidence": "authoritative",
                "data": data,
                "evidence": document.evidence(source, &json_pointer(&[at, &[name.as_str()]].concat())),
            });
            Some(Declaration::of(entity, scheme))
        })
        .collect()
}

/// `apiKey in header X-API-Key`, `http bearer (JWT)`, `oauth2 authorizationCode(read:pets, write:pets)`.
fn signature(scheme: &Value) -> String {
    let text = |key: &str| scheme.get(key).and_then(Value::as_str).unwrap_or_default();
    let kind = text("type");
    match kind {
        "apiKey" => format!("apiKey in {} {}", text("in"), text("name")),
        "http" => {
            let format = text("bearerFormat");
            let scheme = text("scheme").to_lowercase();
            if format.is_empty() {
                format!("http {scheme}")
            } else {
                format!("http {scheme} ({format})")
            }
        }
        "oauth2" => {
            let mut flows: Vec<String> = match scheme.get("flows").and_then(Value::as_object) {
                Some(flows) => flows.iter().map(|(flow, definition)| flow_text(flow, definition)).collect(),
                // Swagger 2.0: one flow, its scopes beside it.
                None => vec![flow_text(text("flow"), scheme)],
            };
            flows.sort();
            format!("oauth2 {}", flows.join(", "))
        }
        "openIdConnect" => format!("openIdConnect {}", text("openIdConnectUrl")),
        other => other.to_owned(),
    }
}

/// An OAuth flow and its scopes, sorted: `implicit(read:pets, write:pets)`.
fn flow_text(flow: &str, definition: &Value) -> String {
    let mut scopes: Vec<&str> = definition
        .get("scopes")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(scope, _)| scope.as_str())
        .collect();
    scopes.sort_unstable();
    format!("{flow}({})", scopes.join(", "))
}

/// What an operation requires: its own `security`, else the document's. Each
/// alternative is one item, its schemes joined with ` + ` (all of them),
/// `petstore_auth(read:pets)`; `anonymous` is the empty alternative. `None`
/// when neither declares any.
pub fn requirements(document: &Document, operation: &Value) -> Option<Vec<String>> {
    let declared = operation.get("security").or_else(|| document.root.get("security"))?;
    Some(declared.as_array()?.iter().filter_map(Value::as_object).map(alternative).collect())
}

fn alternative(requirement: &Map<String, Value>) -> String {
    if requirement.is_empty() {
        return "anonymous".to_owned();
    }
    let mut schemes: Vec<String> = requirement
        .iter()
        .map(|(name, scopes)| {
            let scopes: Vec<&str> = scopes.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if scopes.is_empty() {
                name.clone()
            } else {
                format!("{name}({})", scopes.join(", "))
            }
        })
        .collect();
    schemes.sort();
    schemes.join(" + ")
}
