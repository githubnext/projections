//! The `database/v0` extraction of read schemas and migrations, in the shapes
//! `rails-schema` uses: a `table` per schema (an embedded schema's card is a
//! table too, marked `embedded`), a `column` per column, and `constraint`s for
//! primary keys, foreign keys, indexes and checks.

use crate::migrations::Migrations;
use crate::read::{AssociationKind, Column, Schema, underscore};
use projections_extractor_sdk::{percent, stable};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn id(kind: &str, parts: &[&str]) -> String {
    format!("{kind}:{}", parts.iter().map(|p| percent(p)).collect::<Vec<_>>().join("/"))
}

/// What wasn't read: a file, a line and why.
pub type Skipped = Vec<(String, usize, String)>;

struct Builder {
    entities: Vec<Value>,
    relationships: Vec<Value>,
    ids: BTreeSet<String>,
}

impl Builder {
    fn entity(&mut self, kind: &str, identity: String, label: &str, data: Value, path: &str, line: usize) -> Option<String> {
        if !self.ids.insert(identity.clone()) {
            return None;
        }
        self.entities.push(json!({
            "id":identity,"kind":kind,"label":label,"data":data,"confidence":"authoritative",
            "evidence":[{"kind":"ecto-schema","source":path,"location":{"line":line}}],
        }));
        Some(identity)
    }

    #[allow(clippy::too_many_arguments)]
    fn relationship(&mut self, kind: &str, from: &str, to: &str, discriminator: &str, data: Value, path: &str, line: usize) {
        let identity = id(kind, &[from, to, discriminator]);
        if !self.ids.insert(identity.clone()) {
            return;
        }
        let mut relationship = json!({
            "id":identity,"kind":kind,"from":from,"to":to,"confidence":"authoritative",
            "evidence":[{"kind":"ecto-schema","source":path,"location":{"line":line}}],
        });
        if data.as_object().is_some_and(|data| !data.is_empty()) {
            relationship["data"] = data;
        }
        self.relationships.push(relationship);
    }
}

/// Where each schema's card is: its ID and the columns it has, by module.
struct Table<'a> {
    id: String,
    schema: &'a Schema,
}

impl Table<'_> {
    fn has(&self, column: &str) -> bool {
        self.schema.columns.iter().any(|c| c.name == column)
    }

    /// The column a field is stored in: its `source:`, else its own name.
    fn column_of(&self, field: &str) -> String {
        self.schema
            .columns
            .iter()
            .find(|c| c.field.as_deref() == Some(field))
            .or_else(|| self.schema.columns.iter().find(|c| c.field.is_none() && c.name == field))
            .map_or_else(|| field.to_owned(), |c| c.name.clone())
    }

    fn column_id(&self, column: &str) -> String {
        id("column", &[&self.id, column])
    }

    /// The column a foreign key to this table references by default: its primary key's first column, else `id`.
    fn key(&self) -> String {
        self.schema
            .columns
            .iter()
            .find(|c| c.primary_key)
            .map_or_else(|| "id".to_owned(), |c| c.name.clone())
    }
}

/// Each schema's card ID: `table:<prefix>/<table>`, `embedded:<module>` for an embedded schema. When two modules map
/// one table, the later module's card is `table:<prefix>/<table>/<module>`, labeled with the module.
fn tables(schemas: &[Schema]) -> Vec<(String, String)> {
    let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
    for schema in schemas {
        if let Some(table) = &schema.table {
            *seen.entry((schema.prefix.clone().unwrap_or_default(), table.clone())).or_default() += 1;
        }
    }
    let mut claimed = BTreeSet::new();
    schemas
        .iter()
        .map(|schema| {
            let short = schema.module.rsplit('.').next().unwrap_or(&schema.module).to_owned();
            match &schema.table {
                None => (id("embedded", &[&schema.module]), format!("{short} (embedded)")),
                Some(table) => {
                    let prefix = schema.prefix.clone().unwrap_or_default();
                    let shared = seen[&(prefix.clone(), table.clone())] > 1;
                    if claimed.insert((prefix.clone(), table.clone())) {
                        let label = if shared { format!("{table} ({short})") } else { table.clone() };
                        (id("table", &[&prefix, table]), label)
                    } else {
                        (id("table", &[&prefix, table, &schema.module]), format!("{table} ({short})"))
                    }
                }
            }
        })
        .collect()
}

fn column(builder: &mut Builder, table: &Table, column: &Column) -> Option<String> {
    let mut data = Map::new();
    data.insert("table".into(), json!(table.id));
    data.insert("type".into(), json!(column.r#type));
    data.insert("primaryKey".into(), json!(column.primary_key));
    if column.primary_key {
        data.insert("nullable".into(), json!(false));
    }
    data.insert("hasDefault".into(), json!(column.default.is_some()));
    data.insert("default".into(), json!(column.default));
    if let Some(field) = &column.field {
        data.insert("field".into(), json!(field));
    }
    if let Some(values) = &column.values {
        data.insert("values".into(), json!(values));
    }
    if let Some(association) = &column.association {
        data.insert("association".into(), json!(association));
    }
    if !column.conditions.is_empty() {
        data.insert("conditions".into(), json!(column.conditions));
    }
    if !column.options.is_empty() {
        let options: Map<String, Value> = column.options.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        data.insert("options".into(), Value::Object(options));
    }
    let source = &table.schema.source;
    let identity = builder.entity(
        "column",
        table.column_id(&column.name),
        &column.name,
        Value::Object(data),
        source,
        column.line,
    )?;
    builder.relationship("contains", &table.id, &identity, "", json!({}), source, column.line);
    Some(identity)
}

#[allow(clippy::too_many_arguments)]
fn constraint(
    builder: &mut Builder,
    table: &Table,
    kind: &str,
    discriminator: &str,
    label: &str,
    columns: &[String],
    extra: Map<String, Value>,
    source: &str,
    line: usize,
) -> Option<String> {
    let mut data = Map::new();
    data.insert("table".into(), json!(table.id));
    data.insert("type".into(), json!(kind));
    data.insert("columns".into(), json!(columns));
    data.extend(extra);
    let identity = builder.entity(
        "constraint",
        id("constraint", &[&table.id, kind, discriminator]),
        label,
        Value::Object(data),
        source,
        line,
    )?;
    builder.relationship("contains", &table.id, &identity, "", json!({}), source, line);
    for name in columns {
        if table.has(name) {
            builder.relationship("constrains", &identity, &table.column_id(name), "", json!({}), source, line);
        }
    }
    Some(identity)
}

/// A foreign key from `from`'s `column` to `to`'s `reference`, for the association named `association`.
#[allow(clippy::too_many_arguments)]
fn foreign_key(
    builder: &mut Builder,
    from: &Table,
    column: &str,
    to: Option<&Table>,
    target: &str,
    reference: &str,
    association: &str,
    line: usize,
) {
    // Associations name fields; constraints name the columns they're stored in.
    let column = &from.column_of(column);
    let reference = &to.map_or_else(|| reference.to_owned(), |to| to.column_of(reference));
    let columns = [column.to_owned()];
    let target_id = to.map(|to| to.id.clone());
    let discriminator = format!("{}/{}", stable(&json!(columns)), target_id.as_deref().unwrap_or(target));
    let mut extra = Map::new();
    extra.insert("target".into(), json!(target_id));
    extra.insert("targetModule".into(), json!(target));
    extra.insert("references".into(), json!([reference]));
    extra.insert("association".into(), json!(association));
    let source = &from.schema.source;
    let label = format!("foreign-key ({column})");
    let Some(identity) = constraint(builder, from, "foreign-key", &discriminator, &label, &columns, extra, source, line) else {
        return;
    };
    if let Some(to) = to {
        builder.relationship("references", &identity, &to.id, "", json!({}), source, line);
        if from.has(column) && to.has(reference) {
            builder.relationship(
                "foreign-key",
                &from.column_id(column),
                &to.column_id(reference),
                &identity,
                json!({}),
                source,
                line,
            );
        }
    }
}

/// The entities and relationships of `schemas` and the indexes `migrations` leave on their tables, with the
/// indexes on tables no schema maps.
pub fn extraction(schemas: &[Schema], migrations: &Migrations) -> (Vec<Value>, Vec<Value>, Skipped) {
    let mut builder = Builder {
        entities: vec![],
        relationships: vec![],
        ids: BTreeSet::new(),
    };
    let cards = tables(schemas);
    let tables: Vec<Table> = schemas
        .iter()
        .zip(&cards)
        .map(|(schema, (id, _))| Table { id: id.clone(), schema })
        .collect();
    let by_module: BTreeMap<&str, &Table> = tables.iter().map(|t| (t.schema.module.as_str(), t)).collect();
    for (table, (_, label)) in tables.iter().zip(&cards) {
        let schema = table.schema;
        let mut data = Map::new();
        data.insert("module".into(), json!(schema.module));
        data.insert("database".into(), json!(schema.prefix));
        if schema.table.is_none() {
            data.insert("embedded".into(), json!(true));
        } else {
            data.insert("name".into(), json!(schema.table));
        }
        let associations: Vec<&str> = schema
            .associations
            .iter()
            .filter(|a| {
                !matches!(
                    a.kind,
                    AssociationKind::BelongsTo | AssociationKind::EmbedsOne | AssociationKind::EmbedsMany
                )
            })
            .map(|a| a.text.as_str())
            .collect();
        data.insert("associations".into(), json!(associations));
        if !schema.unread.is_empty() {
            data.insert(
                "unread".into(),
                json!(schema.unread.iter().map(|(_, text)| text).collect::<Vec<_>>()),
            );
        }
        if builder
            .entity("table", table.id.clone(), label, Value::Object(data), &schema.source, schema.line)
            .is_none()
        {
            continue;
        }
        for item in &schema.columns {
            column(&mut builder, table, item);
        }
        let keys: Vec<String> = schema.columns.iter().filter(|c| c.primary_key).map(|c| c.name.clone()).collect();
        if !keys.is_empty() {
            let label = format!("primary-key ({})", keys.join(", "));
            constraint(
                &mut builder,
                table,
                "primary-key",
                &stable(&json!(keys)),
                &label,
                &keys,
                Map::new(),
                &schema.source,
                schema.line,
            );
        }
    }
    // belongs_to declares the foreign key on its own table; has_one and has_many name one on the related table, which
    // is added when that table has the column and no foreign key of its own on it.
    let mut keyed: BTreeSet<(String, String)> = BTreeSet::new();
    for table in &tables {
        for association in table.schema.associations.iter().filter(|a| a.kind == AssociationKind::BelongsTo) {
            let (Some(target), Some(column)) = (&association.target, &association.foreign_key) else {
                continue;
            };
            let to = by_module.get(target.as_str()).copied();
            let reference = association
                .references
                .clone()
                .unwrap_or_else(|| to.map_or_else(|| "id".to_owned(), |t| t.key()));
            let name = format!("belongs_to :{}", association.name);
            foreign_key(&mut builder, table, column, to, target, &reference, &name, association.line);
            keyed.insert((table.id.clone(), table.column_of(column)));
        }
    }
    let mut pairs: BTreeSet<(String, String, String)> = BTreeSet::new();
    for table in &tables {
        for association in &table.schema.associations {
            let Some(target) = association.target.as_deref().and_then(|t| by_module.get(t).copied()) else {
                continue;
            };
            let source = &table.schema.source;
            match association.kind {
                AssociationKind::HasOne | AssociationKind::HasMany => {
                    let column = association
                        .foreign_key
                        .clone()
                        .unwrap_or_else(|| format!("{}_id", underscore(&table.schema.module)));
                    if target.has(&target.column_of(&column)) && keyed.insert((target.id.clone(), target.column_of(&column))) {
                        let reference = association.references.clone().unwrap_or_else(|| table.key());
                        let name = format!("{}.{} :{}", table.schema.module, association.kind.name(), association.name);
                        foreign_key(
                            &mut builder,
                            target,
                            &column,
                            Some(table),
                            &table.schema.module,
                            &reference,
                            &name,
                            association.line,
                        );
                    }
                }
                AssociationKind::ManyToMany => {
                    let through = association.join_through.clone().unwrap_or_default();
                    let (a, b) = if table.id <= target.id {
                        (&table.id, &target.id)
                    } else {
                        (&target.id, &table.id)
                    };
                    if pairs.insert((a.clone(), b.clone(), through.clone())) {
                        let data = json!({"association": association.name, "joinThrough": through});
                        builder.relationship("many-to-many", a, b, &through, data, source, association.line);
                    }
                }
                AssociationKind::EmbedsOne | AssociationKind::EmbedsMany => {
                    let data = json!({"association": association.name, "embed": association.kind.name()});
                    builder.relationship("relation", &table.id, &target.id, &association.name, data, source, association.line);
                }
                AssociationKind::BelongsTo => {}
            }
        }
    }
    // Migration indexes land on the first card of the table they name.
    let mut first: BTreeMap<(String, String), &Table> = BTreeMap::new();
    for table in &tables {
        if let Some(name) = &table.schema.table {
            first
                .entry((table.schema.prefix.clone().unwrap_or_default(), name.clone()))
                .or_insert(table);
        }
    }
    let mut unmatched = vec![];
    for index in migrations.indexes.values() {
        let Some(table) = first.get(&(index.prefix.clone().unwrap_or_default(), index.table.clone())) else {
            unmatched.push((
                index.source.clone(),
                index.line,
                format!("{} {} is on {}, which no schema maps", index.kind, index.name, index.table),
            ));
            continue;
        };
        let mut extra = Map::new();
        extra.insert("databaseName".into(), json!(index.name));
        for (key, value) in &index.options {
            extra.insert(key.clone(), json!(value));
        }
        constraint(
            &mut builder,
            table,
            index.kind,
            &index.name,
            &index.name,
            &index.columns,
            extra,
            &index.source,
            index.line,
        );
    }
    (builder.entities, builder.relationships, unmatched)
}
