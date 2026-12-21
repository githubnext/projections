//! The `database/v0` extraction of read schemas and migrations, in the shapes
//! `rails-schema` uses: a `table` per schema (an embedded schema's card is a
//! table too, marked `embedded`), a `column` per column, and `constraint`s for
//! primary keys, foreign keys, indexes and checks.

use crate::migrations::Migrations;
use crate::read::{AssociationKind, Column, Schema, underscore};
use projections_extractor_sdk::database::{self, Constraint, Emitter, ForeignKey, Origin, item_id as id};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The evidence kind of every item: the Elixir source it was read from.
const EVIDENCE: &str = "ecto-schema";

/// What wasn't read: a file, a line and why.
pub type Skipped = Vec<(String, usize, String)>;

/// Where an item was read.
fn origin(source: &str, line: usize) -> Origin<'_> {
    Origin::new(EVIDENCE, source, line)
}

/// Where each schema's card is: its ID and the columns it has, by module.
struct Table<'a> {
    id: String,
    schema: &'a Schema,
}

impl database::Table for Table<'_> {
    fn id(&self) -> &str {
        &self.id
    }

    fn has_column(&self, name: &str) -> bool {
        self.schema.columns.iter().any(|c| c.name == name)
    }
}

impl Table<'_> {
    fn has(&self, column: &str) -> bool {
        database::Table::has_column(self, column)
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

fn column(emitter: &mut Emitter, table: &Table, column: &Column) {
    let mut data = Map::new();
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
    emitter.column(table, &column.name, data, origin(&table.schema.source, column.line));
}

/// A foreign key from `from`'s `column` to `to`'s `reference`, for the association named `association`.
#[allow(clippy::too_many_arguments)]
fn foreign_key(
    emitter: &mut Emitter,
    from: &Table,
    column: &str,
    to: Option<&Table>,
    target: &str,
    reference: &str,
    association: &str,
    line: usize,
) {
    // Associations name fields; constraints name the columns they're stored in.
    let columns = [from.column_of(column)];
    let references = [to.map_or_else(|| reference.to_owned(), |to| to.column_of(reference))];
    let named = to.map_or(target, |to| to.id.as_str());
    let mut data = Map::new();
    data.insert("targetModule".into(), json!(target));
    data.insert("association".into(), json!(association));
    let key = ForeignKey::new(&columns, &references, to.map(|to| to as &dyn database::Table), named).with_data(data);
    emitter.foreign_key(from, key, origin(&from.schema.source, line));
}

/// The entities and relationships of `schemas` and the indexes `migrations` leave on their tables, with the
/// indexes on tables no schema maps.
pub fn extraction(schemas: &[Schema], migrations: &Migrations) -> (Vec<Value>, Vec<Value>, Skipped) {
    let mut emitter = Emitter::new();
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
        // The prefix is the table's schema in PostgreSQL (its database in MySQL): its namespace.
        if let Some(prefix) = &schema.prefix {
            data.insert("namespace".into(), json!(prefix));
        }
        if schema.table.is_none() {
            data.insert("embedded".into(), json!(true));
        } else {
            data.insert("name".into(), json!(schema.table));
        }
        if !schema.unread.is_empty() {
            data.insert(
                "unread".into(),
                json!(schema.unread.iter().map(|(_, text)| text).collect::<Vec<_>>()),
            );
        }
        if emitter
            .entity(
                "table",
                table.id.clone(),
                label,
                Value::Object(data),
                origin(&schema.source, schema.line),
            )
            .is_none()
        {
            continue;
        }
        for item in &schema.columns {
            column(&mut emitter, table, item);
        }
        let keys: Vec<String> = schema.columns.iter().filter(|c| c.primary_key).map(|c| c.name.clone()).collect();
        if !keys.is_empty() {
            emitter.constraint(table, Constraint::primary_key(&keys), origin(&schema.source, schema.line));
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
            foreign_key(&mut emitter, table, column, to, target, &reference, &name, association.line);
            keyed.insert((table.id.clone(), table.column_of(column)));
        }
    }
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
                            &mut emitter,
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
                    let mut data = Map::new();
                    data.insert("association".into(), json!(association.name));
                    data.insert("joinThrough".into(), json!(through));
                    emitter.many_to_many(&table.id, &target.id, &through, data, origin(source, association.line));
                }
                // An embed is its column, whose type names the embedded schema: it is stored in the table, not linked.
                AssociationKind::EmbedsOne | AssociationKind::EmbedsMany | AssociationKind::BelongsTo => {}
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
        let constraint = Constraint::new(index.kind, &index.name, &index.name, &index.columns).with_data(extra);
        emitter.constraint(*table, constraint, origin(&index.source, index.line));
    }
    let (entities, relationships) = emitter.finish();
    (entities, relationships, unmatched)
}
