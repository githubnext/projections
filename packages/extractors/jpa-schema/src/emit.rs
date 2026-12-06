//! The `database/v0` extraction of a mapped schema, in the shape the other
//! schema extractors use: `table`, `column`, `constraint` and `enum` entities
//! joined by `contains`, `constrains`, `references`, `foreign-key` and
//! `enum-type` relationships.

use crate::index::Source;
use crate::model::{Column, Foreign, Key, KeyKind, Origin, Schema, Span, Table, TableKey};
use projections_extractor_sdk::{percent, stable};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn id(kind: &str, parts: &[&str]) -> String {
    format!("{kind}:{}", parts.iter().map(|part| percent(part)).collect::<Vec<_>>().join("/"))
}

fn table_id(key: &TableKey) -> String {
    id("table", &[key.0.as_deref().unwrap_or(""), &key.1])
}

fn column_id(table: &str, name: &str) -> String {
    id("column", &[table, name])
}

struct Builder<'a> {
    sources: &'a [Source],
    entities: Vec<Value>,
    relationships: Vec<Value>,
    ids: BTreeSet<String>,
}

impl Builder<'_> {
    fn evidence(&self, span: Span) -> Value {
        json!([{"kind":"jpa-mapping","source":self.sources[span.file].path,"location":{"line":span.line.max(1)}}])
    }

    /// Adds an entity unless one with its ID is there already; whether it did.
    fn entity(&mut self, kind: &str, identity: &str, label: &str, data: Value, span: Span) -> bool {
        if !self.ids.insert(identity.to_owned()) {
            return false;
        }
        let evidence = self.evidence(span);
        self.entities
            .push(json!({"id":identity,"kind":kind,"label":label,"data":data,"confidence":"authoritative","evidence":evidence}));
        true
    }

    fn relationship(&mut self, kind: &str, from: &str, to: &str, discriminator: &str, span: Span) {
        let identity = id(kind, &[from, to, discriminator]);
        if self.ids.insert(identity.clone()) {
            let evidence = self.evidence(span);
            self.relationships
                .push(json!({"id":identity,"kind":kind,"from":from,"to":to,"confidence":"authoritative","evidence":evidence}));
        }
    }

    fn column(&mut self, table: &str, column: &Column, primary: bool, enums: &BTreeMap<String, String>) {
        let identity = column_id(table, &column.name);
        let data = json!({
            "table":table,"type":column.ty,"databaseType":column.definition,"nullable":column.nullable,"primaryKey":primary,
            "length":column.length,"precision":column.precision,"scale":column.scale,"generated":column.generated,
            "enumerated":column.enumerated,"default":column.default,"version":column.version,"lob":column.lob,
            "discriminator":column.discriminator,
        });
        if self.entity("column", &identity, &column.name, data, column.span) {
            self.relationship("contains", table, &identity, "", column.span);
            if let Some(enumeration) = column.enumeration.as_ref().and_then(|name| enums.get(name)) {
                self.relationship("enum-type", &identity, enumeration, "", column.span);
            }
        }
    }

    fn constrains(&mut self, constraint: &str, table: &Table, table_id: &str, columns: &[String], span: Span) {
        for column in columns.iter().filter(|column| table.column(column).is_some()) {
            self.relationship("constrains", constraint, &column_id(table_id, column), "", span);
        }
    }

    fn key(&mut self, table: &Table, table_id: &str, key: &Key) {
        let kind = key.kind.as_str();
        let identity = id(
            "constraint",
            &[table_id, kind, &key.name.clone().unwrap_or_else(|| stable(&json!(key.columns)))],
        );
        let label = key.name.clone().unwrap_or_else(|| format!("{kind} ({})", key.columns.join(", ")));
        let mut data = json!({"table":table_id,"type":kind,"columns":key.columns,"databaseName":key.name});
        if let Some(orders) = &key.orders {
            data["orders"] = json!(orders);
        }
        if key.kind == KeyKind::Unique && key.index {
            data["index"] = json!(true);
        }
        if self.entity("constraint", &identity, &label, data, key.span) {
            self.relationship("contains", table_id, &identity, "", key.span);
            self.constrains(&identity, table, table_id, &key.columns, key.span);
        }
    }

    fn foreign(&mut self, schema: &Schema, table: &Table, table_id: &str, foreign: &Foreign) {
        let target = crate::emit::table_id(&foreign.target);
        let identity = id("constraint", &[table_id, "foreign-key", &stable(&json!(foreign.columns)), &target]);
        let label = format!("foreign-key ({})", foreign.columns.join(", "));
        let data = json!({
            "table":table_id,"type":"foreign-key","columns":foreign.columns,"target":target,"references":foreign.references,
            "databaseName":foreign.name,"onDelete":foreign.on_delete,"onUpdate":null,
        });
        if !self.entity("constraint", &identity, &label, data, foreign.span) {
            return;
        }
        self.relationship("contains", table_id, &identity, "", foreign.span);
        let referenced = schema.table(&foreign.target);
        if referenced.is_some() {
            self.relationship("references", &identity, &target, "", foreign.span);
        }
        self.constrains(&identity, table, table_id, &foreign.columns, foreign.span);
        for (column, reference) in foreign.columns.iter().zip(&foreign.references) {
            if table.column(column).is_some() && referenced.is_some_and(|t| t.column(reference).is_some()) {
                self.relationship(
                    "foreign-key",
                    &column_id(table_id, column),
                    &column_id(&target, reference),
                    &identity,
                    foreign.span,
                );
            }
        }
    }
}

/// Enum IDs by qualified name: `enum:<name>`, or `enum:<qualified name>` for names two enums share.
fn enum_ids(schema: &Schema) -> BTreeMap<String, String> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for enumeration in schema.enums.values() {
        *counts.entry(&enumeration.name).or_default() += 1;
    }
    schema
        .enums
        .iter()
        .map(|(qualified, enumeration)| {
            let name = if counts[enumeration.name.as_str()] > 1 {
                qualified
            } else {
                &enumeration.name
            };
            (qualified.clone(), id("enum", &[name]))
        })
        .collect()
}

fn origin(origin: Origin) -> &'static str {
    match origin {
        Origin::Entity => "entity",
        Origin::JoinTable => "join-table",
        Origin::CollectionTable => "collection-table",
    }
}

/// The extraction's entities and relationships.
pub fn emit(schema: &Schema, sources: &[Source]) -> (Vec<Value>, Vec<Value>) {
    let mut builder = Builder {
        sources,
        entities: Vec::new(),
        relationships: Vec::new(),
        ids: BTreeSet::new(),
    };
    let enums = enum_ids(schema);
    for (qualified, enumeration) in &schema.enums {
        builder.entity(
            "enum",
            &enums[qualified],
            &enumeration.name,
            json!({"values":enumeration.values}),
            enumeration.span,
        );
    }
    for table in &schema.tables {
        let identity = table_id(&table.key);
        let data = json!({"namespace":table.key.0,"origin":origin(table.origin)});
        builder.entity("table", &identity, &table.key.1, data, table.span);
        let primary: BTreeSet<&str> = table
            .keys
            .iter()
            .filter(|key| key.kind == KeyKind::Primary)
            .flat_map(|key| key.columns.iter().map(String::as_str))
            .collect();
        for column in &table.columns {
            builder.column(&identity, column, primary.contains(column.name.as_str()), &enums);
        }
    }
    for table in &schema.tables {
        let identity = table_id(&table.key);
        for key in &table.keys {
            builder.key(table, &identity, key);
        }
        for foreign in &table.foreign {
            builder.foreign(schema, table, &identity, foreign);
        }
    }
    (builder.entities, builder.relationships)
}
