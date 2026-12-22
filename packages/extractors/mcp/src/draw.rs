//! The surface as `api/v0` declarations: a tool, prompt, resource or resource template each, with the contract facts
//! the `api-compatibility` comparator's `mcp` rules read, and the estimated tokens of the definition a client lists.

use crate::schema::{input_residue, inputs, parameter, residue, shape, type_ref};
use crate::session::Surface;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, TokenEstimate, fail, stable};
use serde_json::{Map, Value, json};

/// The kind of a tool's entity, and its ID's prefix (`tool:<name>`).
pub const TOOL: &str = "tool";
/// The kind of a prompt's entity (`prompt:<name>`).
pub const PROMPT: &str = "prompt";
/// The kind of a resource's entity (`resource:<uri>`).
pub const RESOURCE: &str = "resource";
/// The kind of a resource template's entity (`resource-template:<uriTemplate>`).
pub const RESOURCE_TEMPLATE: &str = "resource-template";

/// What `metadata.ecosystem` says, which selects the `api-compatibility` comparator's MCP rules.
pub const ECOSYSTEM: &str = "mcp";

/// What a tool without an output schema returns: content blocks.
pub const CONTENT: &str = "content";
/// What a prompt returns: messages.
pub const MESSAGES: &str = "messages";

/// The text a definition's tokens are estimated from: the definition as the server lists it, which a client passes to
/// its model, as compact JSON with its keys in order and without `_meta`, which is for clients, not models.
pub fn listed_text(definition: &Value) -> String {
    let mut listed = definition.clone();
    if let Some(object) = listed.as_object_mut() {
        object.remove("_meta");
    }
    stable(&listed)
}

/// An estimate as the extraction records it.
pub fn tokens_value(estimate: &TokenEstimate) -> Value {
    json!({
        "estimate": estimate.estimate,
        "low": estimate.low,
        "high": estimate.high,
        "estimator": estimate.estimator,
        "family": estimate.family,
    })
}

/// Estimates the tokens of a text.
pub type Estimator<'a> = dyn Fn(&str) -> Result<TokenEstimate> + 'a;

/// The string `field` of `definition`, when it has a nonempty one.
/// The failure of a tool, prompt, resource or resource template the server lists without what names it, as `message`
/// says.
fn unnamed(message: &str) -> anyhow::Error {
    fail(
        "The MCP server lists a tool, prompt or resource without its name: fix the server",
        Some(Diagnostic::new(message)),
    )
}

fn string<'a>(definition: &'a Value, field: &str) -> Option<&'a str> {
    definition.get(field).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// The fields of `definition` an entity shows as they are, when present.
fn copied(definition: &Value, fields: &[&str]) -> Map<String, Value> {
    fields
        .iter()
        .filter_map(|field| {
            definition
                .get(*field)
                .filter(|value| !value.is_null())
                .map(|value| ((*field).to_owned(), value.clone()))
        })
        .collect()
}

/// An entity of `kind` named `key`, labelled `label`, with `data`.
fn entity(kind: &str, key: &str, label: &str, data: Map<String, Value>) -> Value {
    json!({"id": format!("{kind}:{key}"), "kind": kind, "label": label, "data": data, "confidence": "authoritative"})
}

/// A call as `name(a: string, b?: integer)`.
fn call(name: &str, parameters: &[Value]) -> String {
    let parameters: Vec<String> = parameters
        .iter()
        .map(|parameter| {
            let optional = if parameter["optional"] == true { "?" } else { "" };
            format!(
                "{}{optional}: {}",
                parameter["name"].as_str().unwrap_or_default(),
                parameter["type"]["text"].as_str().unwrap_or("any")
            )
        })
        .collect();
    format!("{name}({})", parameters.join(", "))
}

/// A tool's annotations (`readOnlyHint`, `destructiveHint`, …) other than its title, each `name: value`, as attributes.
fn annotations(definition: &Value) -> Vec<String> {
    let Some(annotations) = definition.get("annotations").and_then(Value::as_object) else {
        return vec![];
    };
    let mut names: Vec<&String> = annotations.keys().filter(|name| *name != "title").collect();
    names.sort();
    names
        .into_iter()
        .map(|name| format!("{name}: {}", stable(&annotations[name])))
        .collect()
}

/// A tool: `tool:<name>`, its signature, title, description, input and output schemas and annotations as listed, its
/// estimated tokens, and its contract: a function whose parameters are its inputs, returning its output schema's type
/// (or `content`), with its annotations as attributes and the shape of its schemas, which only the `mcp` rules read.
pub fn tool(definition: &Value, estimate: &Estimator) -> Result<Value> {
    let name = string(definition, "name").ok_or_else(|| unnamed("A tool has no name"))?;
    let input_schema = definition.get("inputSchema").cloned().unwrap_or_else(|| json!({"type": "object"}));
    let parameters: Vec<Value> = inputs(&input_schema).iter().map(parameter).collect();
    let returns = match definition.get("outputSchema") {
        Some(schema) if !schema.is_null() => type_ref(schema),
        _ => json!({"text": CONTENT}),
    };
    let mut native = json!({"inputShape": stable(&shape(&input_schema)), "inputResidue": input_residue(&input_schema)});
    if let Some(schema) = definition.get("outputSchema").filter(|schema| !schema.is_null()) {
        native["outputShape"] = json!(stable(&shape(schema)));
        native["outputResidue"] = json!(stable(&residue(&shape(schema))));
    }
    let mut contract = json!({
        "declaration": "function",
        "term": TOOL,
        "visibility": "public",
        "signatures": [{"parameters": parameters, "returns": returns}],
        "native": native,
    });
    let attributes = annotations(definition);
    if !attributes.is_empty() {
        contract["attributes"] = json!(attributes);
    }
    let mut data = copied(definition, &["description", "inputSchema", "outputSchema", "annotations"]);
    data.insert("signature".into(), json!(call(name, &parameters)));
    let title = string(definition, "title").or_else(|| definition["annotations"]["title"].as_str().filter(|title| !title.is_empty()));
    if let Some(title) = title {
        data.insert("title".into(), json!(title));
    }
    data.insert("tokens".into(), tokens_value(&estimate(&listed_text(definition))?));
    data.insert("contract".into(), contract);
    Ok(entity(TOOL, name, name, data))
}

/// A prompt: `prompt:<name>`, its signature, title, description and arguments as listed, its estimated tokens, and its
/// contract: a function whose parameters are its arguments, each a string, returning messages.
pub fn prompt(definition: &Value, estimate: &Estimator) -> Result<Value> {
    let name = string(definition, "name").ok_or_else(|| unnamed("A prompt has no name"))?;
    let mut arguments: Vec<&Value> = definition
        .get("arguments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    arguments.sort_by_key(|argument| argument["name"].as_str().unwrap_or_default().to_owned());
    let parameters: Vec<Value> = arguments
        .iter()
        .filter_map(|argument| {
            let name = argument["name"].as_str()?;
            Some(json!({
                "name": name,
                "type": {"text": "string", "union": [{"text": "string", "primitive": "string"}]},
                "optional": argument["required"] != true,
                "variadic": false,
                "passing": "value",
            }))
        })
        .collect();
    let contract = json!({
        "declaration": "function",
        "term": PROMPT,
        "visibility": "public",
        "signatures": [{"parameters": parameters, "returns": {"text": MESSAGES}}],
    });
    let mut data = copied(definition, &["title", "description", "arguments"]);
    data.insert("signature".into(), json!(call(name, &parameters)));
    data.insert("tokens".into(), tokens_value(&estimate(&listed_text(definition))?));
    data.insert("contract".into(), contract);
    Ok(entity(PROMPT, name, name, data))
}

/// A resource: `resource:<uri>`, labelled by its name, with its URI as its signature, its title, description, MIME
/// type, size and annotations as listed, its estimated tokens, and its contract: a constant of its MIME type.
pub fn resource(definition: &Value, estimate: &Estimator) -> Result<Value> {
    let uri = string(definition, "uri").ok_or_else(|| unnamed("A resource has no uri"))?;
    let label = string(definition, "name").unwrap_or(uri);
    let contract = json!({
        "declaration": "constant",
        "term": RESOURCE,
        "visibility": "public",
        "type": {"text": string(definition, "mimeType").unwrap_or("unknown")},
    });
    let mut data = copied(
        definition,
        &["uri", "name", "title", "description", "mimeType", "size", "annotations"],
    );
    data.insert("signature".into(), json!(uri));
    data.insert("tokens".into(), tokens_value(&estimate(&listed_text(definition))?));
    data.insert("contract".into(), contract);
    Ok(entity(RESOURCE, uri, label, data))
}

/// A resource template: `resource-template:<uriTemplate>`, labelled by its name, with its URI template as its
/// signature, its title, description, MIME type and annotations as listed, its estimated tokens, and its contract: a
/// function whose parameters are the template's variables (strings; those of a query expansion, `{?q}`, optional),
/// returning its MIME type.
pub fn resource_template(definition: &Value, estimate: &Estimator) -> Result<Value> {
    let template = string(definition, "uriTemplate").ok_or_else(|| unnamed("A resource template has no uriTemplate"))?;
    let label = string(definition, "name").unwrap_or(template);
    let parameters: Vec<Value> = template_variables(template)
        .into_iter()
        .map(|(name, optional)| {
            json!({
                "name": name,
                "type": {"text": "string", "union": [{"text": "string", "primitive": "string"}]},
                "optional": optional,
                "variadic": false,
                "passing": "value",
            })
        })
        .collect();
    let contract = json!({
        "declaration": "function",
        "term": RESOURCE_TEMPLATE,
        "visibility": "public",
        "signatures": [{"parameters": parameters, "returns": {"text": string(definition, "mimeType").unwrap_or("unknown")}}],
    });
    let mut data = copied(
        definition,
        &["uriTemplate", "name", "title", "description", "mimeType", "annotations"],
    );
    data.insert("signature".into(), json!(template));
    data.insert("tokens".into(), tokens_value(&estimate(&listed_text(definition))?));
    data.insert("contract".into(), contract);
    Ok(entity(RESOURCE_TEMPLATE, template, label, data))
}

/// The variables of an RFC 6570 URI template, in order, each once, with whether it is optional: those of a form-style
/// query expansion (`{?q,limit}`, `{&page}`) are.
pub fn template_variables(template: &str) -> Vec<(String, bool)> {
    let mut variables: Vec<(String, bool)> = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else { break };
        let expression = &rest[start + 1..start + end];
        let (operator, list) = match expression.chars().next() {
            Some(c @ ('+' | '#' | '.' | '/' | ';' | '?' | '&')) => (Some(c), &expression[1..]),
            _ => (None, expression),
        };
        let optional = matches!(operator, Some('?' | '&'));
        for name in list.split(',') {
            // A variable's modifiers: a prefix length (`:3`) or an explosion (`*`).
            let name = name.split(':').next().unwrap_or_default().trim_end_matches('*').trim();
            if !name.is_empty() && !variables.iter().any(|(known, _)| known == name) {
                variables.push((name.to_owned(), optional));
            }
        }
        rest = &rest[start + end + 1..];
    }
    variables
}

/// Every declaration of `surface`, in ID order, or the first definition it can't draw as the error.
pub fn declarations(surface: &Surface, estimate: &Estimator) -> Result<Vec<Value>> {
    let mut entities = Vec::new();
    for definition in &surface.tools {
        entities.push(tool(definition, estimate)?);
    }
    for definition in &surface.prompts {
        entities.push(prompt(definition, estimate)?);
    }
    for definition in &surface.resources {
        entities.push(resource(definition, estimate)?);
    }
    for definition in &surface.resource_templates {
        entities.push(resource_template(definition, estimate)?);
    }
    entities.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    if let Some(pair) = entities.windows(2).find(|pair| pair[0]["id"] == pair[1]["id"]) {
        return Err(fail(
            "The MCP server lists a tool, prompt or resource more than once: fix the server",
            Some(Diagnostic::new(format!(
                "The server lists {} {} more than once",
                pair[0]["kind"].as_str().unwrap_or_default(),
                pair[0]["label"]
            ))),
        ));
    }
    Ok(entities)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estimate(text: &str) -> Result<TokenEstimate> {
        Ok(projections_extractor_sdk::estimate_tokens(text, "1", None)?)
    }

    #[test]
    fn a_tool_is_a_function_of_its_inputs() {
        let definition = json!({"name": "search", "description": "Find notes", "_meta": {"owner": "docs"},
            "annotations": {"title": "Search notes", "readOnlyHint": true},
            "inputSchema": {"type": "object", "required": ["query"], "properties": {
                "query": {"type": "string", "description": "Words"}, "limit": {"type": "integer"}}}});
        let drawn = tool(&definition, &estimate).unwrap();
        assert_eq!(drawn["id"], "tool:search");
        assert_eq!(drawn["data"]["signature"], "search(limit?: integer, query: string)");
        assert_eq!(drawn["data"]["title"], "Search notes");
        assert_eq!(drawn["data"]["contract"]["attributes"], json!(["readOnlyHint: true"]));
        assert_eq!(drawn["data"]["contract"]["signatures"][0]["returns"], json!({"text": "content"}));
        assert!(drawn["data"].get("_meta").is_none());
        // The estimate is of what a client lists, without `_meta`.
        let listed = estimate(&listed_text(&definition)).unwrap().estimate;
        assert_eq!(drawn["data"]["tokens"]["estimate"], listed);
        assert!(!listed_text(&definition).contains("owner"));
        assert_eq!(drawn["data"]["tokens"]["estimator"], "1");
    }

    #[test]
    fn template_variables_are_parameters() {
        assert_eq!(
            template_variables("notes://{folder}/note/{id}{?format,lines:3}{&page*}{id}"),
            [
                ("folder".to_owned(), false),
                ("id".to_owned(), false),
                ("format".to_owned(), true),
                ("lines".to_owned(), true),
                ("page".to_owned(), true)
            ]
        );
    }
}
