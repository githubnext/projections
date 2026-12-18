//! The facts the .NET helper reads from an application's EF Core model, as typed values: each table with what EF Core
//! maps to it, the properties each column maps, and each entity type.
//!
//! The convention facts (the properties each column maps and the entity types) are structural: names and types, never
//! a value an application can set from its configuration, environment or secrets, such as an annotation's value, a
//! discriminator value or the constants a query filter captures. An attribute's arguments are compile-time constants of
//! the source.

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The facts of a relational model: its tables, in the model's order, and its entity types, by name.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub tables: Vec<Table>,
    /// Each entity type, owned ones included, by the name EF Core gives it (`Shop.Order`, or an owned type's
    /// `Shop.Order.Shipping#Address`).
    pub entity_types: BTreeMap<String, EntityType>,
}

impl Facts {
    /// The facts the helper wrote.
    pub fn from_value(value: Value) -> Result<Self> {
        serde_json::from_value(value).context("The .NET helper wrote EF Core facts this library can't read")
    }

    /// The entity type named `name`.
    pub fn entity_type(&self, name: &str) -> Option<&EntityType> {
        self.entity_types.get(name)
    }
}

/// One table.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub name: String,
    pub schema: Option<String>,
    pub comment: Value,
    pub columns: Vec<Column>,
    /// Its primary key and unique keys.
    pub keys: Vec<Key>,
    pub indexes: Vec<Index>,
    pub checks: Vec<Check>,
    pub foreign_keys: Vec<ForeignKey>,
    /// The entity types mapped to it, by name: more than one for a hierarchy in one table or owned types in their
    /// owner's.
    pub entity_types: Vec<String>,
}

impl Table {
    /// Its ID ([`crate::table_id`]).
    pub fn id(&self) -> String {
        crate::table_id(self.schema.as_deref(), &self.name)
    }

    /// How it reads: `schema.name`, or its name without a schema.
    pub fn label(&self) -> String {
        match &self.schema {
            Some(schema) => format!("{schema}.{}", self.name),
            None => self.name.clone(),
        }
    }

    /// The column named `name`.
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.name == name)
    }
}

/// One column.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Column {
    pub name: String,
    /// What the built-in draws: its store type, nullability, sizes, defaults, collation, comment and value generation.
    pub data: Map<String, Value>,
    /// The properties it maps, each entity type's, ordered by entity type and property.
    pub mappings: Vec<Mapping>,
}

impl Column {
    /// Whether every property it maps is a shadow property, one with no CLR member.
    pub fn shadow(&self) -> bool {
        !self.mappings.is_empty() && self.mappings.iter().all(|mapping| mapping.shadow)
    }
}

/// A property a column maps.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapping {
    /// The entity type that declares it.
    pub entity_type: String,
    pub property: String,
    /// Its CLR type's ID (`System.Private.CoreLib:System.Int32`).
    pub clr_type: Option<String>,
    /// Whether it has no CLR member: a property only the model has, such as a tenant key a convention adds.
    pub shadow: bool,
    /// Its value converter's type ID, when it has one.
    pub converter: Option<String>,
    /// The CLR type its value converter stores it as.
    pub provider_clr_type: Option<String>,
    /// The attributes declared on its CLR member.
    pub attributes: Vec<Attribute>,
    /// The keys of the annotations EF Core holds on it (`HasAnnotation`), sorted; never their values.
    pub annotations: Vec<String>,
}

impl Mapping {
    /// Whether EF Core holds an annotation keyed `key` on it.
    pub fn has_annotation(&self, key: &str) -> bool {
        self.annotations.iter().any(|annotation| annotation == key)
    }

    /// The attribute of the type `id` declared on its CLR member.
    pub fn attribute(&self, id: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attribute| attribute.kind == id)
    }
}

/// A primary key or unique key.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Key {
    pub name: String,
    pub columns: Vec<String>,
    pub primary: bool,
}

/// An index.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Index {
    pub name: String,
    pub columns: Vec<String>,
    pub unique: Value,
    pub filter: Value,
    /// Each column's sort order (EF Core 7 and later), or null when every column is ascending.
    pub descending: Value,
}

/// A check constraint.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Check {
    pub name: String,
    pub sql: Value,
}

/// A foreign key.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForeignKey {
    pub name: String,
    pub columns: Vec<String>,
    pub principal_table: TableName,
    pub principal_columns: Vec<String>,
    /// What the database does when the principal row is deleted (`Cascade`, `Restrict`, …).
    pub on_delete: String,
}

/// A table's name and schema.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TableName {
    pub name: String,
    pub schema: Option<String>,
}

/// One entity type.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityType {
    pub name: String,
    /// Its CLR type's ID, without one for a shared-type entity (a property bag).
    pub clr_type: Option<String>,
    /// Its CLR type's facts: its names, namespace, assembly, base types, interfaces and attributes.
    #[serde(rename = "type")]
    pub type_facts: Option<TypeFacts>,
    /// The entity type it derives from in the model.
    pub base_type: Option<String>,
    pub discriminator_property: Option<String>,
    /// Whether it is owned, so its properties are mapped into its owner's table unless it has one of its own.
    pub owned: bool,
    pub ownership: Option<Ownership>,
    /// Whether it has a query filter (`HasQueryFilter`).
    pub query_filter: bool,
    /// The keys of the annotations EF Core holds on it (`HasAnnotation`), sorted; never their values.
    pub annotations: Vec<String>,
}

impl EntityType {
    /// Whether its CLR type implements the interface `id` (`Shop:Shop.ITenantScoped`).
    pub fn implements(&self, id: &str) -> bool {
        self.type_facts
            .as_ref()
            .is_some_and(|facts| facts.interfaces.iter().any(|interface| interface == id))
    }

    /// The attribute of the type `id` declared on its CLR type.
    pub fn attribute(&self, id: &str) -> Option<&Attribute> {
        self.type_facts.as_ref()?.attributes.iter().find(|attribute| attribute.kind == id)
    }

    /// Whether EF Core holds an annotation keyed `key` on it.
    pub fn has_annotation(&self, key: &str) -> bool {
        self.annotations.iter().any(|annotation| annotation == key)
    }
}

/// What owns an owned entity type.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Ownership {
    /// The owner entity type's name.
    pub owner: Option<String>,
    /// The owner's navigation to it.
    pub navigation: Option<String>,
}

/// A CLR type's facts.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeFacts {
    /// How .NET writes it.
    pub label: String,
    pub name: String,
    pub namespace: Option<String>,
    pub assembly: String,
    pub base_types: Vec<String>,
    pub interfaces: Vec<String>,
    pub attributes: Vec<Attribute>,
}

/// An attribute, read without running it. Its arguments are compile-time constants of the source.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Attribute {
    /// Its type's ID.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its constructor arguments.
    pub arguments: Vec<Value>,
    /// Its named arguments.
    pub named: BTreeMap<String, Value>,
}
