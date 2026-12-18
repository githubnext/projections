//! A tool's input schema as `api/v0` contract facts: each property a parameter, named and typed as JSON Schema
//! types it, with the union constituents compatibility rules compare.

use projections_extractor_sdk::stable;
use serde_json::{Map, Value, json};

/// The keywords that only document a schema, which a schema's shape ([`shape`]) leaves out.
pub const DOCUMENTATION_KEYWORDS: [&str; 6] = ["description", "title", "examples", "$comment", "markdownDescription", "deprecated"];

/// The keywords that constrain a value, which a parameter's attributes name (`maximum: 50`).
pub const CONSTRAINT_KEYWORDS: [&str; 14] = [
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "minLength",
    "maxLength",
    "pattern",
    "format",
    "minItems",
    "maxItems",
    "uniqueItems",
    "minProperties",
    "maxProperties",
];

/// Keywords whose value is a map of names to schemas.
const SCHEMA_MAPS: [&str; 5] = ["properties", "patternProperties", "$defs", "definitions", "dependentSchemas"];
/// Keywords whose value is a schema.
const SCHEMAS: [&str; 10] = [
    "items",
    "not",
    "if",
    "then",
    "else",
    "additionalProperties",
    "contains",
    "propertyNames",
    "unevaluatedItems",
    "unevaluatedProperties",
];
/// Keywords whose value is a list of schemas.
const SCHEMA_LISTS: [&str; 4] = ["anyOf", "oneOf", "allOf", "prefixItems"];

/// One constituent of a type: its text and the primitive a JSON value of it is, if it is a primitive or a literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constituent {
    pub text: String,
    pub primitive: Option<&'static str>,
}

/// The primitive a JSON value is: an integer is a number, as JSON has only numbers.
fn primitive_of(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "string",
        Value::Number(_) => "number",
        Value::Bool(_) => "boolean",
        Value::Null => "null",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// The constituents of the type `schema` describes: its literals (`enum`, `const`), its types, or the alternatives
/// `anyOf` and `oneOf` list, each once. A schema that says nothing of its type is `any`.
pub fn constituents(schema: &Value) -> Vec<Constituent> {
    let mut found: Vec<Constituent> = Vec::new();
    let mut add = |constituent: Constituent| {
        if !found.iter().any(|known| known.text == constituent.text) {
            found.push(constituent);
        }
    };
    let Some(object) = schema.as_object() else {
        // `true` accepts anything; `false` nothing.
        let text = if schema == &Value::Bool(false) { "never" } else { "any" };
        add(Constituent {
            text: text.into(),
            primitive: None,
        });
        return found;
    };
    if let Some(value) = object.get("const") {
        add(literal(value));
    } else if let Some(values) = object.get("enum").and_then(Value::as_array) {
        values.iter().map(literal).for_each(&mut add);
    } else if let Some(alternatives) = ["anyOf", "oneOf"]
        .iter()
        .find_map(|keyword| object.get(*keyword).and_then(Value::as_array))
    {
        alternatives.iter().flat_map(constituents).for_each(&mut add);
    } else if let Some(reference) = object.get("$ref").and_then(Value::as_str) {
        add(Constituent {
            text: reference.rsplit('/').next().unwrap_or(reference).to_owned(),
            primitive: None,
        });
    } else {
        let types: Vec<&str> = match object.get("type") {
            Some(Value::String(name)) => vec![name.as_str()],
            Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
            _ if object.contains_key("properties") => vec!["object"],
            _ => vec![],
        };
        if types.is_empty() {
            add(Constituent {
                text: "any".into(),
                primitive: None,
            });
        }
        for name in types {
            add(match name {
                "string" => primitive("string"),
                "boolean" => primitive("boolean"),
                "null" => primitive("null"),
                "number" => primitive("number"),
                // Every integer is a number, so a parameter that took integers and now takes numbers widens.
                "integer" => Constituent {
                    text: "integer".into(),
                    primitive: Some("number"),
                },
                "array" => Constituent {
                    text: array_text(object.get("items")),
                    primitive: None,
                },
                "object" => Constituent {
                    text: object_text(object),
                    primitive: None,
                },
                other => Constituent {
                    text: other.to_owned(),
                    primitive: None,
                },
            });
        }
    }
    found
}

/// A primitive type, which is its own primitive.
fn primitive(name: &'static str) -> Constituent {
    Constituent {
        text: name.into(),
        primitive: Some(name),
    }
}

/// A literal: its JSON text, of its primitive.
fn literal(value: &Value) -> Constituent {
    let primitive = primitive_of(value);
    Constituent {
        text: stable(value),
        primitive: matches!(primitive, "string" | "number" | "boolean" | "null").then_some(primitive),
    }
}

/// The text of a type: its constituents joined with `|`.
pub fn type_text(schema: &Value) -> String {
    constituents(schema)
        .into_iter()
        .map(|constituent| constituent.text)
        .collect::<Vec<_>>()
        .join(" | ")
}

/// An array of `items`: `string[]`, `(string | null)[]`, or `any[]`.
fn array_text(items: Option<&Value>) -> String {
    let element = items.map_or_else(|| "any".to_owned(), type_text);
    if element.contains(' ') {
        format!("({element})[]")
    } else {
        format!("{element}[]")
    }
}

/// An object as its properties type it, `{id: string, tags?: string[]}`, or `object` when it declares none.
fn object_text(object: &Map<String, Value>) -> String {
    let Some(properties) = object
        .get("properties")
        .and_then(Value::as_object)
        .filter(|properties| !properties.is_empty())
    else {
        return "object".into();
    };
    let required = required(object);
    let fields: Vec<String> = sorted(properties)
        .into_iter()
        .map(|(name, schema)| {
            let optional = if required.contains(&name.as_str()) { "" } else { "?" };
            format!("{name}{optional}: {}", type_text(schema))
        })
        .collect();
    format!("{{{}}}", fields.join(", "))
}

/// The names `required` lists.
fn required(object: &Map<String, Value>) -> Vec<&str> {
    object
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// A map's entries by name, so the same schema always reads the same whatever order it was written in.
fn sorted(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries
}

/// The `api/v0` type of `schema`: its text and its constituents.
pub fn type_ref(schema: &Value) -> Value {
    let constituents = constituents(schema);
    let union: Vec<Value> = constituents
        .iter()
        .map(|constituent| match constituent.primitive {
            Some(primitive) => json!({"text": constituent.text, "primitive": primitive}),
            None => json!({"text": constituent.text}),
        })
        .collect();
    let text = constituents
        .into_iter()
        .map(|constituent| constituent.text)
        .collect::<Vec<_>>()
        .join(" | ");
    json!({"text": text, "union": union})
}

/// One input of a tool, as its schema's properties declare it.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub name: String,
    pub schema: Value,
    pub required: bool,
}

/// The inputs an object schema's properties declare, by name.
pub fn inputs(schema: &Value) -> Vec<Input> {
    let Some(object) = schema.as_object() else {
        return vec![];
    };
    let required = required(object);
    object
        .get("properties")
        .and_then(Value::as_object)
        .map(sorted)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, schema)| Input {
            name: name.clone(),
            schema: schema.clone(),
            required: required.contains(&name.as_str()),
        })
        .collect()
}

/// An input as an `api/v0` parameter: its name, type, whether a call may omit it, its default and its constraints
/// (`maximum: 50`) as attributes.
pub fn parameter(input: &Input) -> Value {
    let mut parameter = json!({
        "name": input.name,
        "type": type_ref(&input.schema),
        "optional": !input.required,
        "variadic": false,
        "passing": "value",
    });
    if let Some(default) = input.schema.get("default") {
        parameter["default"] = json!(stable(default));
    }
    let attributes = constraints(&input.schema);
    if !attributes.is_empty() {
        parameter["attributes"] = json!(attributes);
    }
    parameter
}

/// A schema's constraints on its value, each `keyword: value`, in [`CONSTRAINT_KEYWORDS`]' order.
pub fn constraints(schema: &Value) -> Vec<String> {
    CONSTRAINT_KEYWORDS
        .iter()
        .filter_map(|keyword| schema.get(*keyword).map(|value| format!("{keyword}: {}", stable(value))))
        .collect()
}

/// `schema` without what only documents it ([`DOCUMENTATION_KEYWORDS`]), at every depth: two schemas with the same
/// shape accept the same values. A property named like a keyword (`description`) is kept.
pub fn shape(schema: &Value) -> Value {
    let Some(object) = schema.as_object() else {
        return schema.clone();
    };
    let mut shaped = Map::new();
    for (keyword, value) in object {
        if DOCUMENTATION_KEYWORDS.contains(&keyword.as_str()) {
            continue;
        }
        let value = if SCHEMA_MAPS.contains(&keyword.as_str()) {
            match value.as_object() {
                Some(map) => Value::Object(map.iter().map(|(name, schema)| (name.clone(), shape(schema))).collect()),
                None => value.clone(),
            }
        } else if SCHEMAS.contains(&keyword.as_str()) {
            shape(value)
        } else if SCHEMA_LISTS.contains(&keyword.as_str()) {
            match value.as_array() {
                Some(list) => Value::Array(list.iter().map(shape).collect()),
                None => value.clone(),
            }
        } else {
            value.clone()
        };
        shaped.insert(keyword.clone(), value);
    }
    Value::Object(shaped)
}

/// The keywords a type's text says (`type_text`), and an object's `required`, which its parameters' optionality says.
const TYPED_KEYWORDS: [&str; 4] = ["type", "enum", "const", "required"];

/// Where a type's text reads a schema's parts (`type_text`): each property's, an array's items' and each alternative of
/// `anyOf`. Every other keyword holding schemas (`oneOf`, whose alternatives exclude each other as no union says,
/// `allOf`, `not`, `if`, `then`, `else`, `patternProperties`, a schema in `additionalProperties`…) is a constraint no
/// type text shows, kept whole.
const TYPED_MAPS: [&str; 1] = ["properties"];
const TYPED_SCHEMAS: [&str; 1] = ["items"];
const TYPED_LISTS: [&str; 1] = ["anyOf"];

/// Whether the type text reads `keyword` of `object`: its type, enum and const always, and its `required` only beside
/// the `properties` it marks optional or not (an alternative's `required` alone is a constraint).
fn typed(keyword: &str, object: &Map<String, Value>) -> bool {
    TYPED_KEYWORDS.contains(&keyword) && (keyword != "required" || object.contains_key("properties"))
}

/// What a shaped schema says beyond its types: `schema` without [`TYPED_KEYWORDS`] where the type text reads them (at
/// its root, and down its properties, items and `anyOf` alternatives), and without what that leaves empty (a property,
/// an item or an alternative that said only its type). What remains (a nested constraint, `additionalProperties`, a
/// `pattern` inside an array, an alternative's `required`, and every `oneOf`, `allOf`, `not` or conditional whole) is
/// what no type text shows.
pub fn residue(schema: &Value) -> Value {
    let Some(object) = schema.as_object() else {
        return schema.clone();
    };
    let mut kept = Map::new();
    for (keyword, value) in object {
        if typed(keyword, object) {
            continue;
        }
        let value = if TYPED_MAPS.contains(&keyword.as_str()) {
            match value.as_object() {
                Some(map) => Value::Object(
                    map.iter()
                        .map(|(name, schema)| (name.clone(), residue(schema)))
                        .filter(|(_, rest)| !is_empty(rest))
                        .collect(),
                ),
                None => value.clone(),
            }
        } else if TYPED_SCHEMAS.contains(&keyword.as_str()) {
            residue(value)
        } else if TYPED_LISTS.contains(&keyword.as_str()) {
            match value.as_array() {
                Some(list) => Value::Array(list.iter().map(residue).filter(|rest| !is_empty(rest)).collect()),
                None => value.clone(),
            }
        } else {
            value.clone()
        };
        if !is_empty(&value) {
            kept.insert(keyword.clone(), value);
        }
    }
    Value::Object(kept)
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.is_empty(),
        Value::Array(list) => list.is_empty(),
        _ => false,
    }
}

/// What a tool's input schema says that its parameters don't, as canonical JSON: `schema`, the schema's own residue
/// without its properties, and `properties`, each property's residue without the default and constraints its parameter
/// records. A comparison reads a property's only where both revisions have it, since a property added or removed is
/// its parameter's change.
pub fn input_residue(schema: &Value) -> Value {
    let shaped = shape(schema);
    // Its own residue is read with its properties beside it (its `required` marks them), then compared without them.
    let mut own = residue(&shaped);
    if let Some(object) = own.as_object_mut() {
        object.remove("properties");
    }
    let properties: Map<String, Value> = shaped
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, property)| {
            let mut property = property.clone();
            if let Some(object) = property.as_object_mut() {
                object.remove("default");
                for keyword in CONSTRAINT_KEYWORDS {
                    object.remove(keyword);
                }
            }
            (name.clone(), json!(stable(&residue(&property))))
        })
        .collect();
    json!({"schema": stable(&own), "properties": properties})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_read_as_their_constituents() {
        let text = |schema: Value| type_text(&schema);
        assert_eq!(text(json!({"type": "string"})), "string");
        assert_eq!(text(json!({"type": ["integer", "null"]})), "integer | null");
        assert_eq!(text(json!({"enum": ["asc", "desc"]})), "\"asc\" | \"desc\"");
        assert_eq!(
            text(json!({"type": "array", "items": {"type": ["string", "null"]}})),
            "(string | null)[]"
        );
        assert_eq!(
            text(json!({"type": "object", "properties": {"b": {"type": "number"}, "a": {"type": "string"}}, "required": ["a"]})),
            "{a: string, b?: number}"
        );
        assert_eq!(
            text(json!({"anyOf": [{"type": "string"}, {"$ref": "#/$defs/Note"}, {"type": "string"}]})),
            "string | Note"
        );
        assert_eq!(text(json!({})), "any");
        assert_eq!(
            type_ref(&json!({"type": "integer"})),
            json!({"text": "integer", "union": [{"text": "integer", "primitive": "number"}]})
        );
    }

    #[test]
    fn inputs_are_parameters_by_name() {
        let schema = json!({"type": "object", "required": ["query"], "properties": {
            "query": {"type": "string", "description": "What to find"},
            "limit": {"type": "integer", "maximum": 50, "minimum": 1, "default": 10},
        }});
        let parameters: Vec<Value> = inputs(&schema).iter().map(parameter).collect();
        assert_eq!(
            parameters,
            [
                json!({"name": "limit", "type": {"text": "integer", "union": [{"text": "integer", "primitive": "number"}]},
                    "optional": true, "variadic": false, "passing": "value", "default": "10",
                    "attributes": ["minimum: 1", "maximum: 50"]}),
                json!({"name": "query", "type": {"text": "string", "union": [{"text": "string", "primitive": "string"}]},
                    "optional": false, "variadic": false, "passing": "value"}),
            ]
        );
    }

    #[test]
    fn a_residue_is_what_no_type_or_parameter_says() {
        let schema = json!({"type": "object", "required": ["q"], "additionalProperties": false, "properties": {
            "q": {"type": "string", "maxLength": 80},
            "tags": {"type": "array", "items": {"type": "string", "pattern": "^[a-z]+$"}},
            "page": {"type": "integer", "default": 1},
        }});
        assert_eq!(
            input_residue(&schema),
            json!({"schema": "{\"additionalProperties\":false}", "properties": {
                "page": "{}", "q": "{}", "tags": "{\"items\":{\"pattern\":\"^[a-z]+$\"}}"}})
        );
        assert_eq!(residue(&json!({"anyOf": [{"type": "string"}, {"type": "null"}]})), json!({}));
        // What no type shows is kept whole, typed keywords and all: a call it now rejects is a change.
        let guarded = json!({"type": "string", "not": {"const": "blocked"}, "allOf": [{"required": ["q"]}]});
        assert_eq!(
            residue(&guarded),
            json!({"not": {"const": "blocked"}, "allOf": [{"required": ["q"]}]})
        );
        // A `oneOf` excludes what its alternatives share, and an alternative's `required` says which inputs it needs.
        let exclusive = json!({"oneOf": [{"type": "string"}, {"enum": ["a"]}]});
        assert_eq!(residue(&exclusive), exclusive);
        let either = json!({"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"],
            "anyOf": [{"required": ["a"]}, {"required": ["b"]}]});
        assert_eq!(residue(&either), json!({"anyOf": [{"required": ["a"]}, {"required": ["b"]}]}));
    }

    #[test]
    fn a_shape_leaves_out_documentation_but_keeps_properties_named_like_it() {
        let schema = json!({"type": "object", "description": "Find notes", "properties": {
            "description": {"type": "string", "description": "Text to match", "maxLength": 80},
            "tags": {"type": "array", "items": {"type": "string", "title": "Tag"}},
        }, "anyOf": [{"required": ["description"], "$comment": "either"}]});
        assert_eq!(
            shape(&schema),
            json!({"type": "object", "properties": {
                "description": {"type": "string", "maxLength": 80},
                "tags": {"type": "array", "items": {"type": "string"}},
            }, "anyOf": [{"required": ["description"]}]})
        );
    }
}
