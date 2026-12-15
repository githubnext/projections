//! The facts the Django helper reads from the initialized model registry, as typed values: each model the inputs keep,
//! with its table, columns, keys, indexes, constraints and relations as Django resolves them, and the convention facts
//! a team's conventions are made of.
//!
//! The convention facts are structural: class names, method resolution orders, and the names of class attributes,
//! declared `Meta` options and field options, never their values. A running project can set any value from its
//! settings, environment or secrets, and an extraction never holds such a value unless a tool marks it safe or the
//! definition opts in.

use crate::constants::FACTS_VERSION;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The facts of a Django project's model registry.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    /// `django-models/v0`.
    #[serde(rename = "facts")]
    pub version: String,
    /// Django's version (`5.2.1`).
    pub django: String,
    /// Python's version (`3.12.4`).
    pub python: String,
    /// The settings module.
    pub settings: String,
    /// The engine of the database alias whose backend gives column types (`django.db.backends.postgresql`).
    pub backend: String,
    /// The app labels `inputs.apps` keeps, sorted, or `None` for every app.
    pub apps: Option<Vec<String>>,
    /// Each concrete model of the kept apps, auto-created many-to-many tables included, in the registry's order.
    pub models: Vec<Model>,
    /// What the helper recorded as null because it has no stable form, each naming where it is.
    pub limitations: Vec<String>,
}

impl Facts {
    /// The facts the helper wrote.
    pub fn from_value(value: Value) -> Result<Self> {
        let facts: Facts = serde_json::from_value(value).context("The Django helper wrote facts this library can't read")?;
        ensure!(
            facts.version == FACTS_VERSION,
            "The Django helper wrote {} facts; this library reads {FACTS_VERSION}",
            facts.version
        );
        Ok(facts)
    }

    /// The model labelled `label` (`shop.Order`), when the inputs keep its app.
    pub fn model(&self, label: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.label == label)
    }
}

/// One concrete model and its table.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// `app_label.ObjectName` (`shop.Order`).
    pub label: String,
    pub app: String,
    pub name: String,
    /// The table's name, `db_table`, whether declared or derived.
    pub table: String,
    /// The model class's qualified name (`shop.models.Order`).
    pub class: String,
    /// The model class's bases in method resolution order, by qualified name, without itself and `object`: the
    /// mixins and abstract models it inherits from (`shop.models.SoftDeleteModel`), and Django's own.
    pub bases: Vec<String>,
    /// The names of the plain public class attributes of the model and its bases (constants and collections, not
    /// fields, managers, methods, classes or descriptors) whose nearest declaration is plain, sorted. Never their
    /// values.
    pub attributes: Vec<String>,
    /// The names of the `Meta` options the model's own `Meta` declares, sorted: not one it inherits from an abstract
    /// parent's `Meta` or a `Meta` its own subclasses, and not a derived `db_table`. Never their values.
    pub declared: Vec<String>,
    /// Each manager, by name, and its class's qualified name.
    pub managers: BTreeMap<String, String>,
    pub managed: bool,
    /// Whether Django created it, as it does a many-to-many relation's table.
    pub auto_created: bool,
    pub tablespace: Option<String>,
    pub comment: Option<String>,
    /// Each field with a column, in declaration order.
    pub fields: Vec<Field>,
    /// A composite primary key's columns (Django 5.2 `CompositePrimaryKey`).
    pub primary_key: Option<Vec<String>>,
    /// Each `unique_together` group's columns.
    #[serde(deserialize_with = "groups")]
    pub unique_together: Vec<Vec<String>>,
    /// Each `index_together` group's columns (before Django 5.1).
    #[serde(deserialize_with = "groups")]
    pub index_together: Vec<Vec<String>>,
    pub indexes: Vec<Index>,
    pub constraints: Vec<Constraint>,
    /// Each foreign key and one-to-one field, in declaration order.
    pub relations: Vec<Relation>,
}

impl Model {
    /// Whether the model inherits from the class `class` (a qualified name, `shop.models.SoftDeleteModel`).
    pub fn inherits(&self, class: &str) -> bool {
        self.bases.iter().any(|base| base == class)
    }

    /// The field named `name`.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// Whether the model's own `Meta` declares the option `option` (`db_table`), rather than Django deriving it.
    pub fn declares(&self, option: &str) -> bool {
        self.declared.iter().any(|declared| declared == option)
    }

    /// Whether the model or a base declares the plain class attribute `name` (`soft_delete = True`).
    pub fn has_attribute(&self, name: &str) -> bool {
        self.attributes.iter().any(|attribute| attribute == name)
    }
}

/// One field with a column.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub name: String,
    pub column: String,
    /// The field class's qualified name (`shop.fields.EncryptedTextField`).
    pub class: String,
    /// The field class's bases in method resolution order, by qualified name, without itself and `object`.
    pub bases: Vec<String>,
    /// How the field deconstructs, as migrations write it, when it can.
    pub deconstructed: Option<Deconstructed>,
    pub primary_key: bool,
    pub unique: bool,
    pub db_index: bool,
    /// The column's data as the built-in draws it, its values serialized and defaults never evaluated.
    pub data: Map<String, Value>,
}

impl Field {
    /// Whether the field is of the class `class` (a qualified name), or a subclass of it.
    pub fn is_a(&self, class: &str) -> bool {
        self.class == class || self.bases.iter().any(|base| base == class)
    }

    /// Whether the field was declared with the option `name` (`max_length`), as `deconstruct()` gives its options.
    pub fn has_option(&self, name: &str) -> bool {
        self.deconstructed
            .as_ref()
            .is_some_and(|deconstructed| deconstructed.options.iter().any(|option| option == name))
    }
}

/// How a field deconstructs.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Deconstructed {
    /// The import path migrations write (`django.db.models.CharField`, `shop.fields.EncryptedTextField`).
    pub path: String,
    /// The names of the options it was declared with, sorted. Never their values.
    pub options: Vec<String>,
}

/// One `Meta.indexes` index.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Index {
    pub name: String,
    /// Its columns: none for an index of expressions.
    #[serde(deserialize_with = "columns")]
    pub columns: Vec<String>,
    /// How Django deconstructs it, or null when it has no stable form.
    pub definition: Value,
    /// Each column's order, `asc` or `desc`.
    pub orders: Vec<String>,
}

/// One `Meta.constraints` constraint.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Constraint {
    pub name: String,
    /// `unique`, `check` or `constraint` (another class).
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(deserialize_with = "columns")]
    pub columns: Vec<String>,
    /// How Django deconstructs it, or null when it has no stable form.
    pub definition: Value,
}

/// One foreign key or one-to-one field.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub field: String,
    /// Its columns.
    pub columns: Vec<String>,
    /// The target's columns it references.
    pub references: Vec<String>,
    /// Each column and the target column it references.
    pub pairs: Vec<Pair>,
    pub target: Target,
    /// Whether the database enforces it (`db_constraint`).
    pub database_constraint: bool,
    /// What Django's ORM does when the target is deleted (`{"callable": "django.db.models.deletion.CASCADE"}`).
    pub on_delete: Value,
}

/// A column of a relation and the column it references.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub table: String,
    pub column: String,
    pub target_table: String,
    pub target_column: String,
}

/// The model a relation targets.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Target {
    pub model: String,
    pub table: String,
    /// Whether the inputs keep its app, so its table is drawn.
    pub selected: bool,
}

/// Columns as the helper writes them: a field Django has no column for (a composite primary key named in a constraint)
/// is an empty name, which no `constrains` link is drawn to.
fn columns<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let columns = Vec::<Option<String>>::deserialize(deserializer)?;
    Ok(columns.into_iter().map(Option::unwrap_or_default).collect())
}

/// Groups of [`columns`].
fn groups<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Vec<String>>, D::Error> {
    let groups = Vec::<Vec<Option<String>>>::deserialize(deserializer)?;
    Ok(groups
        .into_iter()
        .map(|group| group.into_iter().map(Option::unwrap_or_default).collect())
        .collect())
}
