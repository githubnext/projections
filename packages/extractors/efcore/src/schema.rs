//! The extraction a composition draws, and the drawing utilities its passes share, so an extension's items read like
//! the built-in's.
//!
//! The built-in's IDs, with each part a JSON string (or `null`) written as .NET writes one:
//!
//! - a table: `table:[<schema>,<name>]`;
//! - a column: `<table ID>:column:<name>`;
//! - a primary or unique key: `<table ID>:key:<name>`; an index: `<table ID>:index:<name>`; a check constraint:
//!   `<table ID>:check:<name>`;
//! - a foreign key, a relationship: `<table ID>:foreign-key:<name>`;
//! - any other relationship: `edge:<kind>:[<from>,<to>]`.
//!
//! Items an extension adds use kinds and ID prefixes of their own, so they never collide with these.

use crate::constants::{AUTHORITATIVE, DELETE, EDGE_PREFIX, ESCAPED, LAST_CONTROL, SCHEMA, TABLE_PREFIX, UTF16_UNITS};
use crate::facts::Facts;
use anyhow::{Result, bail};
use projections_extractor_sdk::extraction;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// `text` as a JSON string, written as System.Text.Json's default encoder writes one.
pub fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for character in text.chars() {
        escape(&mut out, character);
    }
    out.push('"');
    out
}

/// Writes `character` as System.Text.Json's default encoder does in a string: a backslash and the short control
/// escapes as JSON writes them, and every other control character, HTML-sensitive or non-ASCII one as `\uXXXX` UTF-16
/// code units, in upper case.
fn escape(out: &mut String, character: char) {
    match character {
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        _ if character <= LAST_CONTROL || character == DELETE || !character.is_ascii() || ESCAPED.contains(&character) => {
            let mut units = [0u16; UTF16_UNITS];
            for unit in character.encode_utf16(&mut units) {
                let _ = write!(out, "\\u{unit:04X}");
            }
        }
        _ => out.push(character),
    }
}

/// Compares IDs as .NET's ordinal comparison does: by their UTF-16 code units.
pub fn ordinal(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The ID of the table `name` in `schema`.
pub fn table_id(schema: Option<&str>, name: &str) -> String {
    let schema = schema.map_or_else(|| "null".to_owned(), json_string);
    format!("{TABLE_PREFIX}[{schema},{}]", json_string(name))
}

/// The ID of the part of the kind `part` (`column`, `key`, `index`, `check`, `foreign-key`) named `name` of the table
/// `table` (its ID).
pub fn part_id(table: &str, part: &str, name: &str) -> String {
    format!("{table}:{part}:{}", json_string(name))
}

/// The ID of the column `name` of the table `table` (its ID).
pub fn column_id(table: &str, name: &str) -> String {
    part_id(table, "column", name)
}

/// The ID of a relationship of the kind `kind` from `from` to `to`.
pub fn edge_id(kind: &str, from: &str, to: &str) -> String {
    format!("{EDGE_PREFIX}{kind}:[{},{}]", json_string(from), json_string(to))
}

/// The entities and relationships drawn so far, by ID.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub entities: BTreeMap<String, Value>,
    pub relationships: BTreeMap<String, Value>,
}

impl Graph {
    /// Draws the entity `id`. An ID drawn already fails.
    pub fn add_entity(&mut self, id: &str, kind: &str, label: &str, data: Value) -> Result<()> {
        if self.entities.contains_key(id) {
            bail!("Ambiguous database identity {id}");
        }
        let entity = json!({"id": id, "kind": kind, "label": label, "data": data, "confidence": AUTHORITATIVE, "evidence": []});
        self.entities.insert(id.to_owned(), entity);
        Ok(())
    }

    /// The entity `id`, to change what it says.
    pub fn entity(&mut self, id: &str) -> Option<&mut Value> {
        self.entities.get_mut(id)
    }

    /// Draws a relationship of the kind `kind` from `from` to `to` ([`edge_id`]), once, and returns its ID.
    pub fn link(&mut self, kind: &str, from: &str, to: &str) -> String {
        let id = edge_id(kind, from, to);
        self.relationship(&id, kind, from, to, Map::new());
        id
    }

    /// Draws the relationship `id`, once, with `data`.
    pub fn relationship(&mut self, id: &str, kind: &str, from: &str, to: &str, data: Map<String, Value>) {
        self.relationships
            .entry(id.to_owned())
            .or_insert_with(|| json!({"id": id, "kind": kind, "from": from, "to": to, "data": data, "confidence": AUTHORITATIVE}));
    }
}

/// What a composition's passes share: the facts, the graph they draw and the metadata.
#[derive(Clone, Debug, Default)]
pub struct Schema {
    pub facts: Facts,
    pub graph: Graph,
    pub metadata: Map<String, Value>,
}

impl Schema {
    /// A schema with nothing drawn from `facts` yet.
    pub fn new(facts: Facts) -> Self {
        Schema {
            facts,
            ..Schema::default()
        }
    }

    /// The `database/v0` extraction drawn: entities and relationships in .NET's ordinal order of their IDs, and the
    /// metadata.
    pub fn into_extraction(self) -> Value {
        let mut entities: Vec<Value> = self.graph.entities.into_values().collect();
        let mut relationships: Vec<Value> = self.graph.relationships.into_values().collect();
        for items in [&mut entities, &mut relationships] {
            items.sort_by(|a, b| ordinal(a["id"].as_str().unwrap_or_default(), b["id"].as_str().unwrap_or_default()));
        }
        extraction(SCHEMA, entities, relationships, Some(Value::Object(self.metadata)))
    }
}
