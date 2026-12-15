//! A declaration's attributes (`data.attributes`): what its contract says
//! beside its signature, each a name and a value. Its security requirements,
//! its responses' headers and the `x-` extensions `inputs.extensions` keeps
//! are attributes; the
//! `format` and `pattern` of its types are quiet ones, which the api renderer
//! draws with less emphasis, so a changed pattern doesn't dominate its row.

use serde_json::{Value, json};

/// The attributes, in order: security, the contract's others (response headers), extensions, then the quiet details;
/// `None` when there are none.
pub fn attributes(
    security: Option<String>,
    contract: Vec<(String, String)>,
    extensions: Vec<(String, String)>,
    details: Vec<(String, String)>,
) -> Option<Value> {
    let mut items: Vec<Value> = security
        .map(|value| json!({"name": "security", "value": value}))
        .into_iter()
        .collect();
    items.extend(contract.into_iter().map(|(name, value)| json!({"name": name, "value": value})));
    items.extend(extensions.into_iter().map(|(name, value)| json!({"name": name, "value": value})));
    items.extend(
        details
            .into_iter()
            .map(|(name, value)| json!({"name": name, "value": value, "quiet": true})),
    );
    (!items.is_empty()).then_some(Value::Array(items))
}

/// Sets `data.attributes` when there are any.
pub fn set(data: &mut Value, attributes: Option<Value>) {
    if let Some(attributes) = attributes {
        data["attributes"] = attributes;
    }
}
