//! The extraction a pipeline draws, and the drawing utilities its stages share, so an extension's items read like
//! the built-in's.
//!
//! The built-in's IDs, each part percent-encoded and the parts joined with `/`:
//!
//! - a table: `table:<table>`;
//! - a column: `column:<table ID>/<column>`;
//! - a key, index or constraint: `constraint:<table ID>/<type>/<name>`, or, without a name, `<type>` and the JSON
//!   list of its columns;
//! - a relationship: `<kind>:<from>/<to>/<discriminator>`, the discriminator empty but for a foreign key's column
//!   links, which name the key.
//!
//! Items an extension adds use kinds and ID prefixes of their own, so they never collide with these.

use crate::constants::{AUTHORITATIVE, COLUMN, CONSTRAINS, CONSTRAINT, CONTAINS, EVIDENCE, SCHEMA, TABLE};
use crate::facts::{Facts, Model};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, database_extraction, extraction, fail, percent, stable};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// An ID: `kind` and the percent-encoded `parts`, joined with `/`.
pub fn identity(kind: &str, parts: &[&str]) -> String {
    let parts: Vec<String> = parts.iter().map(|part| percent(part)).collect();
    format!("{kind}:{}", parts.join("/"))
}

/// The ID of the table `table`.
pub fn table_id(table: &str) -> String {
    identity(TABLE, &[table])
}

/// The ID of the column `column` of the table `table`.
pub fn column_id(table: &str, column: &str) -> String {
    identity(COLUMN, &[&table_id(table), column])
}

/// The ID of a key, index or constraint of the type `kind` on `table`: by its name, or without one by its columns.
pub fn constraint_id(table: &str, kind: &str, columns: &[String], name: Option<&str>) -> String {
    let discriminator = name.map_or_else(|| stable(&json!(columns)), str::to_owned);
    identity(CONSTRAINT, &[&table_id(table), kind, &discriminator])
}

/// The ID of a relationship of the kind `kind` from `from` to `to`, told apart from another between them by
/// `discriminator`.
pub fn edge_id(kind: &str, from: &str, to: &str, discriminator: &str) -> String {
    identity(kind, &[from, to, discriminator])
}

/// The entities and relationships drawn so far, by ID.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub entities: BTreeMap<String, Value>,
    pub relationships: BTreeMap<String, Value>,
}

impl Graph {
    /// Draws the entity `id`, with Django's `_meta` of `model` as its evidence. An ID drawn already fails: two models
    /// share a table, or a model declares a key twice.
    pub fn add_entity(&mut self, kind: &str, id: &str, label: &str, data: Value, model: &Model) -> Result<()> {
        if self.entities.contains_key(id) {
            return Err(fail(
                "Two models declare one table, column or key: give each its own name, or keep one's app out with inputs.apps",
                Some(Diagnostic::new(format!("{}: Ambiguous database identity {id}", model.label))),
            ));
        }
        let entity = json!({
            "id": id, "kind": kind, "label": label, "data": data, "confidence": AUTHORITATIVE,
            "evidence": [{"kind": EVIDENCE, "source": model.label}],
        });
        self.entities.insert(id.to_owned(), entity);
        Ok(())
    }

    /// The entity `id`, to change what it says.
    pub fn entity(&mut self, id: &str) -> Option<&mut Value> {
        self.entities.get_mut(id)
    }

    /// Draws a relationship of the kind `kind` from `from` to `to` ([`edge_id`]), once, and returns its ID.
    pub fn link(&mut self, kind: &str, from: &str, to: &str, discriminator: &str) -> String {
        let id = edge_id(kind, from, to, discriminator);
        self.relationships
            .entry(id.clone())
            .or_insert_with(|| json!({"id": id, "kind": kind, "from": from, "to": to, "confidence": AUTHORITATIVE}));
        id
    }

    /// Draws a key, index or constraint of the type `kind` on `model`'s table ([`constraint_id`]), with `options`
    /// in its data, its `contains` link from the table and a `constrains` link to each column. Returns its ID.
    pub fn constraint(
        &mut self,
        model: &Model,
        kind: &str,
        columns: &[String],
        name: Option<&str>,
        options: Map<String, Value>,
    ) -> Result<String> {
        let table = table_id(&model.table);
        let id = constraint_id(&model.table, kind, columns, name);
        let mut data = Map::new();
        data.insert("table".into(), json!(table));
        data.insert("type".into(), json!(kind));
        data.insert("columns".into(), json!(columns));
        data.insert("databaseName".into(), json!(name));
        data.extend(options);
        let label = name.map_or_else(|| format!("{kind} ({})", columns.join(", ")), str::to_owned);
        self.add_entity(CONSTRAINT, &id, &label, Value::Object(data), model)?;
        self.link(CONTAINS, &table, &id, "");
        for column in columns.iter().filter(|column| !column.is_empty()) {
            self.link(CONSTRAINS, &id, &column_id(&model.table, column), "");
        }
        Ok(id)
    }
}

/// What a pipeline's stages share: the facts, the graph they draw and the metadata.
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

    /// The `database/v0` extraction drawn: entities and relationships in ID order, and the metadata.
    pub fn into_extraction(self) -> Result<Value> {
        let entities = self.graph.entities.into_values().collect();
        let relationships = self.graph.relationships.into_values().collect();
        database_extraction(extraction(SCHEMA, entities, relationships, Some(Value::Object(self.metadata))))
    }
}
