//! Each built-in format's fields and strictness, for the authoring guide, read from its JSON schema so the guide can't
//! drift from what the engine checks: the `data` fields it types, which are required, and which objects are closed.

use serde_json::Value;

/// A schema's JSON and its reference page, by schema or vocabulary ID.
fn schema(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "graph/v0" => (include_str!("../../../schemas/schemas/graph/v0.json"), "graph"),
        "dag/v0" => (include_str!("../../../schemas/schemas/dag/v0.json"), "dag"),
        "treemap/v0" => (include_str!("../../../schemas/schemas/treemap/v0.json"), "treemap"),
        "metrics/v0" => (include_str!("../../../schemas/schemas/metrics/v0.json"), "metrics"),
        "api/v0" => (include_str!("../../../schemas/schemas/api/v0.json"), "api"),
        "database/v0" => (include_str!("../../../schemas/schemas/database/v0.json"), "database"),
        "architecture/v0" => (include_str!("../../../schemas/schemas/architecture/v0.json"), "architecture"),
        "dependency-injection/v0" => (
            include_str!("../../../schemas/schemas/vocabularies/dependency-injection/v0.json"),
            "vocabularies-dependency-injection",
        ),
        "infrastructure/v0" => (
            include_str!("../../../schemas/schemas/vocabularies/infrastructure/v0.json"),
            "vocabularies-infrastructure",
        ),
        "runtime-policy/v0" => (
            include_str!("../../../schemas/schemas/vocabularies/runtime-policy/v0.json"),
            "vocabularies-runtime-policy",
        ),
        "agentic-workflows/v0" => (
            include_str!("../../../schemas/schemas/vocabularies/agentic-workflows/v0.json"),
            "vocabularies-agentic-workflows",
        ),
        "scenarios/v0" => (
            include_str!("../../../schemas/schemas/vocabularies/scenarios/v0.json"),
            "vocabularies-scenarios",
        ),
        _ => return None,
    })
}

/// One typed `data` field.
struct Field {
    /// `entity` or `relationship`.
    on: &'static str,
    name: String,
    kind: String,
    /// Required wherever it applies, or only on the kinds a condition selects.
    required: Option<bool>,
}

/// The note on schema or vocabulary `id`: its typed `data` fields, required ones and closed objects, then the link to
/// its reference page.
pub(super) fn note(id: &str) -> Option<String> {
    let (text, page) = schema(id)?;
    let document: Value = serde_json::from_str(text).ok()?;
    let mut fields = Vec::new();
    walk(&document["$defs"]["refinement"], None, false, &mut fields);
    let link = format!("{}docs/reference/schemas/{page}.md", crate::docs::DOCS_BASE);
    if fields.is_empty() {
        return Some(format!(
            "Fields and strictness: no typed `data`, so every `data` field is open JSON ({link})."
        ));
    }
    let groups: Vec<String> = [("entity", "on entities"), ("relationship", "on relationships")]
        .iter()
        .filter_map(|(on, words)| {
            let described: Vec<String> = fields
                .iter()
                .filter(|field| field.on == *on)
                .map(|field| describe(field, &document["$defs"]))
                .collect();
            (!described.is_empty()).then(|| format!("{words}, {}", list(&described)))
        })
        .collect();
    Some(format!(
        "Fields and strictness: the engine checks, {}; other `data` fields are open JSON ({link}).",
        groups.join("; and ")
    ))
}

/// Collects the `data` fields a refinement types, under `entities` or `relationships`, following `allOf`, `anyOf`,
/// `oneOf`, array items and a condition's `then` (whose requirements hold only on the kinds it selects).
fn walk(node: &Value, on: Option<&'static str>, conditional: bool, fields: &mut Vec<Field>) {
    for key in ["allOf", "anyOf", "oneOf"] {
        for item in node[key].as_array().into_iter().flatten() {
            walk(item, on, conditional, fields);
        }
    }
    walk_child(&node["items"], on, conditional, fields);
    walk_child(&node["then"], on, true, fields);
    let Some(properties) = node["properties"].as_object() else {
        return;
    };
    for (key, child) in properties {
        match (key.as_str(), on) {
            ("entities", _) => walk(child, Some("entity"), conditional, fields),
            ("relationships", _) => walk(child, Some("relationship"), conditional, fields),
            ("data", Some(on)) => {
                let required: Vec<&str> = child["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                for (name, schema) in child["properties"].as_object().into_iter().flatten() {
                    let needed = required.contains(&name.as_str());
                    match fields.iter_mut().find(|field| field.on == on && field.name == *name) {
                        Some(field) if needed => field.required = Some(field.required.unwrap_or(true) && conditional),
                        Some(_) => {}
                        None => fields.push(Field {
                            on,
                            name: name.clone(),
                            kind: kind(schema),
                            required: needed.then_some(conditional),
                        }),
                    }
                }
                walk(child, Some(on), conditional, fields);
            }
            _ => {}
        }
    }
}

fn walk_child(node: &Value, on: Option<&'static str>, conditional: bool, fields: &mut Vec<Field>) {
    if node.is_object() {
        walk(node, on, conditional, fields);
    }
}

/// A field's type in words: its JSON types, or the definition it refers to.
fn kind(schema: &Value) -> String {
    if let Some(reference) = schema["$ref"].as_str() {
        let name = reference.rsplit('/').next().unwrap_or(reference);
        return match (reference.starts_with('#'), name) {
            (true, _) => format!("`{name}`"),
            (false, "text") => "string".to_owned(),
            (false, "json") => "JSON".to_owned(),
            (false, other) => other.to_owned(),
        };
    }
    match &schema["type"] {
        Value::String(single) if single == "array" => format!("array of {}", kind(&schema["items"])),
        Value::String(single) => single.clone(),
        Value::Array(types) => types.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" or "),
        _ if schema["enum"].is_array() => "one of its values".to_owned(),
        _ => "JSON".to_owned(),
    }
}

fn describe(field: &Field, definitions: &Value) -> String {
    let required = match field.required {
        Some(false) => ", required",
        Some(true) => ", required on the kinds that carry it",
        None => "",
    };
    let mut text = format!("`data.{}` ({}{required})", field.name, field.kind);
    // A closed object it refers to: no fields beyond its own, and the ones it requires.
    let closed = field
        .kind
        .trim_matches('`')
        .split_whitespace()
        .last()
        .map(|name| &definitions[name.trim_matches('`')])
        .filter(|definition| definition["additionalProperties"] == false);
    if let Some(definition) = closed {
        let needed: Vec<String> = definition["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|name| format!("`{name}`"))
            .collect();
        text.push_str(&format!(
            ", a closed object: no fields beyond its schema's{}",
            if needed.is_empty() {
                String::new()
            } else {
                format!(", and {} required", list(&needed))
            }
        ));
    }
    text
}

/// `a`, `a and b`, `a, b and c`.
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_s_contract_is_closed_with_its_required_facts() {
        let api = note("api/v0").unwrap();
        assert!(
            api.contains("on entities, `data.signature` (string, required on the kinds that carry it)"),
            "{api}"
        );
        assert!(
            api.contains(
                "`data.contract` (`contract`), a closed object: no fields beyond its schema's, and `declaration`, `term` and `visibility` required"
            ),
            "{api}"
        );
        assert!(api.ends_with("docs/reference/schemas/api.md)."), "{api}");
        assert!(note("metrics/v0").unwrap().contains("`data.value` (number, required)"));
        assert!(note("database/v0").unwrap().contains("; and on relationships, `data.columns`"));
        assert!(note("graph/v0").unwrap().starts_with("Fields and strictness: no typed `data`"));
        for id in projections_engine::SCHEMAS {
            assert!(note(id).is_some(), "{id} has no note");
        }
        for (vocabulary, _) in projections_engine::VOCABULARIES {
            assert!(note(vocabulary).is_some(), "{vocabulary} has no note");
        }
    }
}
