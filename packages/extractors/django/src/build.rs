//! The `database/v0` extraction of the project state: tables, columns, keys,
//! indexes and constraints, with the identities `django-schema` gives them.

mod columns;
mod keys;
mod tables;
mod through;
mod values;

use crate::fields::{self, Backend};
use crate::state::{Field, Model, Opaque, Origin, State};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, percent, stable};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn id(kind: &str, parts: &[&str]) -> String {
    format!("{kind}:{}", parts.iter().map(|p| percent(p)).collect::<Vec<_>>().join("/"))
}

fn table_id(table: &str) -> String {
    id("table", &[table])
}

fn column_id(table: &str, column: &str) -> String {
    id("column", &[&table_id(table), column])
}

/// What a static reading leaves to these inputs: the backend whose column
/// types it writes, the Django class a custom field class stands for, and
/// the model a swappable setting names.
pub struct Settings<'a> {
    pub backend: Backend,
    pub fields: &'a BTreeMap<String, &'static str>,
    pub swappable: &'a dyn Fn(&str) -> Option<String>,
}

struct Builder<'a> {
    settings: &'a Settings<'a>,
    /// The models with tables, by app and lowercased name.
    models: BTreeMap<(String, String), &'a Model>,
    entities: Vec<Value>,
    relationships: Vec<Value>,
    ids: BTreeSet<String>,
    opaque: Vec<Opaque>,
    external: BTreeSet<String>,
}

fn evidence(origin: &Origin) -> Value {
    json!([{"kind":"django-migration","source":origin.path,"location":{"line":origin.line}}])
}

impl<'a> Builder<'a> {
    fn entity(&mut self, kind: &str, identity: String, label: &str, data: Value, origin: &Origin) -> Result<bool> {
        if !self.ids.insert(identity.clone()) {
            if kind == "constraint" {
                // The same key declared twice (a unique field and a one-column unique_together) is one key.
                return Ok(false);
            }
            return Err(fail(
                "The migrations declare one table, column or key twice: give each model its own table",
                Some(
                    Diagnostic::new(format!("{identity} is declared more than once; two models may share a table"))
                        .at(&origin.path, Some(origin.line as u64)),
                ),
            ));
        }
        self.entities.push(json!({
            "id":identity,"kind":kind,"label":label,"data":data,"confidence":"authoritative","evidence":evidence(origin),
        }));
        Ok(true)
    }

    fn relationship(&mut self, kind: &str, from: &str, to: &str, discriminator: &str, origin: &Origin) {
        let identity = id(kind, &[from, to, discriminator]);
        if self.ids.insert(identity.clone()) {
            self.relationships.push(json!({
                "id":identity,"kind":kind,"from":from,"to":to,"confidence":"authoritative","evidence":evidence(origin),
            }));
        }
    }

    /// The Django class a field is (its own, or the one `inputs.fields` maps
    /// a custom class to), or `None` for a custom class, recorded as opaque.
    fn class(&mut self, model: &Model, name: &str, field: &Field) -> Option<&'static str> {
        let path = field.class();
        let class = fields::django_class(&path).or_else(|| self.settings.fields.get(&path).copied());
        if class.is_none() {
            self.opaque.push(Opaque {
                kind: "field".into(),
                detail: format!("{}.{}.{name}: {path}", model.app, model.name),
                origin: field.origin.clone(),
            });
        }
        class
    }

    fn quiet_class(&self, field: &Field) -> Option<&'static str> {
        let path = field.class();
        fields::django_class(&path).or_else(|| self.settings.fields.get(&path).copied())
    }

    #[allow(clippy::too_many_arguments)]
    fn constraint(
        &mut self,
        table: &str,
        kind: &str,
        columns: &[String],
        name: Option<&str>,
        options: Map<String, Value>,
        origin: &Origin,
        known: &BTreeSet<String>,
    ) -> Result<String> {
        let table_key = table_id(table);
        let discriminator = name.map_or_else(|| stable(&json!(columns)), str::to_owned);
        let identity = id("constraint", &[&table_key, kind, &discriminator]);
        let mut data = Map::new();
        data.insert("table".into(), json!(table_key));
        data.insert("type".into(), json!(kind));
        data.insert("columns".into(), json!(columns));
        data.insert("databaseName".into(), json!(name));
        data.extend(options);
        let label = name.map_or_else(|| format!("{kind} ({})", columns.join(", ")), str::to_owned);
        if self.entity("constraint", identity.clone(), &label, Value::Object(data), origin)? {
            self.relationship("contains", &table_key, &identity, "", origin);
            for column in columns.iter().filter(|c| known.contains(*c)) {
                self.relationship("constrains", &identity, &column_id(table, column), "", origin);
            }
        }
        Ok(identity)
    }
}

/// What building an extraction found.
pub struct Built {
    pub entities: Vec<Value>,
    pub relationships: Vec<Value>,
    /// Custom field classes and relations to swappable settings no input names.
    pub opaque: Vec<Opaque>,
    /// The models outside the apps read that keys reference.
    pub external: Vec<String>,
}

/// The entities and relationships of `state`, the opaque content building
/// them found (custom field classes, unresolved swappable relations) and the
/// models outside the apps read that keys reference.
pub fn extraction(state: &State, settings: &Settings) -> Result<Built> {
    let swapped = |model: &Model| {
        model.swappable.as_deref().is_some_and(|name| {
            (settings.swappable)(name).is_some_and(|label| label.to_lowercase() != format!("{}.{}", model.app, model.name).to_lowercase())
        })
    };
    let models: BTreeMap<(String, String), &Model> = state
        .models
        .iter()
        .filter(|(_, model)| !model.proxy && !swapped(model))
        .map(|(key, model)| (key.clone(), model))
        .collect();
    let mut builder = Builder {
        settings,
        models: models.clone(),
        entities: vec![],
        relationships: vec![],
        ids: BTreeSet::new(),
        opaque: vec![],
        external: BTreeSet::new(),
    };
    let mut columns = tables::Columns::new();
    // Tables and columns first, so every key can find the column it references.
    for model in models.values() {
        tables::table(&mut builder, model, &mut columns)?;
    }
    for model in models.values() {
        tables::keys(&mut builder, model, &mut columns)?;
    }
    Ok(Built {
        external: builder.external.iter().cloned().collect(),
        entities: builder.entities,
        relationships: builder.relationships,
        opaque: builder.opaque,
    })
}
