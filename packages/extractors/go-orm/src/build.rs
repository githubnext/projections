//! The `database/v0` extraction of the models, in the shapes the other schema built-ins write: a `table` per model,
//! a `column` per column, and `constraint`s for primary keys, indexes and foreign keys. A foreign key is a GORM
//! association's, or, where the ORM declares none (xorm never does), a `<table>_id` column's, inferred by its name
//! and marked so.

use crate::model::{Association, Column, Index, Model, Shape};
use crate::naming;
use projections_extractor_sdk::database::{self, Confidence, Constraint, Emitter, ForeignKey, Origin, item_id as id};
use projections_extractor_sdk::stable;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The evidence kind of every item: the Go source it was read from.
const EVIDENCE: &str = "go-orm-schema";
/// The suffix of a column a foreign key is inferred for, after the table it names.
const KEY_SUFFIX: &str = "_id";

/// Where an item the code declares was read.
fn declared(source: &str, line: usize) -> Origin<'_> {
    Origin::new(EVIDENCE, source, line)
}

/// A model's card: its ID and the model.
struct Table<'a> {
    id: String,
    model: &'a Model,
}

impl database::Table for Table<'_> {
    fn id(&self) -> &str {
        &self.id
    }

    fn has_column(&self, name: &str) -> bool {
        self.model.columns.iter().any(|item| item.name == name)
    }
}

/// Each model's card ID and label: `table:<table>`; when two models map one table, the later is
/// `table:<table>/<package.Type>`, labelled with its type.
fn cards(models: &[Model]) -> Vec<(String, String)> {
    let mut claimed = BTreeSet::new();
    models
        .iter()
        .map(|model| {
            if claimed.insert(model.table.clone()) {
                (id("table", &[&model.table]), model.table.clone())
            } else {
                let go_type = model.go_type();
                (id("table", &[&model.table, &go_type]), format!("{} ({go_type})", model.table))
            }
        })
        .collect()
}

fn column(emitter: &mut Emitter, table: &Table, column: &Column) {
    let mut data = Map::new();
    data.insert("type".into(), json!(column.r#type));
    data.insert("databaseType".into(), json!(column.sql_type));
    data.insert("primaryKey".into(), json!(column.primary_key));
    if let Some(nullable) = column.nullable {
        data.insert("nullable".into(), json!(nullable));
    }
    data.insert("hasDefault".into(), json!(column.default.is_some()));
    data.insert("default".into(), json!(column.default));
    data.insert("field".into(), json!(column.field));
    if column.auto_increment {
        data.insert("autoIncrement".into(), json!(true));
    }
    if let Some(role) = column.role {
        data.insert("role".into(), json!(role));
    }
    emitter.column(table, &column.name, data, declared(&column.source, column.line));
}

fn index(emitter: &mut Emitter, table: &Table, index: &Index) {
    let kind = if index.unique { "unique" } else { "index" };
    let discriminator = index.name.clone().unwrap_or_else(|| stable(&json!(index.columns)));
    let label = match &index.name {
        Some(name) => format!("{kind} {name} ({})", index.columns.join(", ")),
        None => format!("{kind} ({})", index.columns.join(", ")),
    };
    let mut data = Map::new();
    if let Some(name) = &index.name {
        data.insert("name".into(), json!(name));
    }
    let constraint = Constraint::new(kind, discriminator, label, &index.columns).with_data(data);
    emitter.constraint(table, constraint, declared(&index.source, index.line));
}

/// A foreign key from `columns` to `to`'s `references`, paired by position, told apart by its columns and `to`'s ID.
fn foreign_key<'a>(columns: &'a [String], to: &'a Table, references: &'a [String], data: Map<String, Value>) -> ForeignKey<'a> {
    ForeignKey::new(columns, references, Some(to), &to.id).with_data(data)
}

/// A tag's comma-separated field names (`TenantID,UserID`).
fn field_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|field| !field.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The columns of `fields` in `model`, in order; none unless every field is one of its columns.
fn columns_of(model: &Model, fields: &[String]) -> Option<Vec<String>> {
    let columns: Option<Vec<String>> = fields
        .iter()
        .map(|field| model.column_of_field(field).map(|column| column.name.clone()))
        .collect();
    columns.filter(|columns| !columns.is_empty())
}

/// A model's primary key columns' fields, in order.
fn key_fields(model: &Model) -> Vec<String> {
    model
        .columns
        .iter()
        .filter(|column| column.primary_key)
        .map(|column| column.field.clone())
        .collect()
}

/// The columns an association's key references in `model`: the tag's `references` fields, else its primary key.
fn referenced(model: &Model, references: Option<&str>) -> Option<Vec<String>> {
    match references {
        Some(fields) => columns_of(model, &field_list(fields)),
        None => columns_of(model, &key_fields(model)),
    }
}

/// The GORM association's foreign key: on its own table (belongs-to) when it has the key's fields, else on the
/// target's (has-one, has-many), as GORM decides; or a many-to-many link through its join table. A composite key
/// (`foreignKey:TenantID,UserID;references:TenantID,ID`, or a composite primary key) pairs its fields by position.
/// The `(table, column)`s it keys.
fn association(
    emitter: &mut Emitter,
    owner: &Table,
    association: &Association,
    tables: &BTreeMap<&crate::model::Key, &Table>,
) -> Vec<(String, String)> {
    let Some(target) = tables.get(&association.target) else {
        return vec![];
    };
    let spec = &association.spec;
    let extra = |kind: &str| {
        let mut data = Map::new();
        data.insert("association".into(), json!(format!("{kind} {}", association.field)));
        data
    };
    if let (Shape::Many, Some(join)) = (association.shape, &spec.many_to_many) {
        let mut data = Map::new();
        data.insert("association".into(), json!(association.field));
        data.insert("joinTable".into(), json!(join));
        emitter.many_to_many(&owner.id, &target.id, join, data, declared(&association.source, association.line));
        return vec![];
    }
    let keyed = |table: &Table, columns: &[String]| columns.iter().map(|column| (table.id.clone(), column.clone())).collect();
    // belongs-to: this model holds `<Field><TargetKey>` for each of the target's key fields (or the tag's foreignKey).
    if association.shape == Shape::One {
        let fields = spec.foreign_key.as_deref().map_or_else(
            || {
                key_fields(target.model)
                    .iter()
                    .map(|key| format!("{}{key}", association.field))
                    .collect()
            },
            field_list,
        );
        if let (Some(columns), Some(references)) = (
            columns_of(owner.model, &fields),
            referenced(target.model, spec.references.as_deref()),
        ) && columns.len() == references.len()
        {
            let key = foreign_key(&columns, target, &references, extra("belongs-to"));
            emitter.foreign_key(owner, key, declared(&association.source, association.line));
            return keyed(owner, &columns);
        }
    }
    // has-one, has-many: the target holds `<Owner><OwnerKey>` for each of this model's key fields.
    let fields = spec.foreign_key.as_deref().map_or_else(
        || {
            key_fields(owner.model)
                .iter()
                .map(|key| format!("{}{key}", owner.model.key.1))
                .collect()
        },
        field_list,
    );
    let (Some(columns), Some(references)) = (
        columns_of(target.model, &fields),
        referenced(owner.model, spec.references.as_deref()),
    ) else {
        return vec![];
    };
    if columns.len() != references.len() {
        return vec![];
    }
    let kind = if association.shape == Shape::One { "has-one" } else { "has-many" };
    let key = foreign_key(&columns, owner, &references, extra(kind));
    emitter.foreign_key(*target, key, declared(&association.source, association.line));
    keyed(target, &columns)
}

/// The table a `<name>_id` column names: one given the name `<name>`, or GORM's plural of it, and only then one a
/// stage renamed to either. A column is written against the names the code gives tables, so with a `shop_` prefix
/// `shop_user_id` is `ShopUser`'s (given `shop_users`), not `User`'s (now `shop_users`, or `shop_user`).
fn named_table<'a>(column: &str, given: &BTreeMap<&str, &'a Table<'a>>, renamed: &BTreeMap<&str, &'a Table<'a>>) -> Option<&'a Table<'a>> {
    let name = column.strip_suffix(KEY_SUFFIX).filter(|name| !name.is_empty())?;
    // The plural only when the name itself isn't a table's.
    let plural = std::cell::OnceCell::new();
    [given, renamed]
        .into_iter()
        .find_map(|by_name| {
            by_name
                .get(name)
                .or_else(|| by_name.get(plural.get_or_init(|| naming::plural(name)).as_str()))
        })
        .copied()
}

/// The extraction's entities and relationships.
pub fn extraction(models: &[Model], infer: bool) -> (Vec<Value>, Vec<Value>) {
    let mut emitter = Emitter::new();
    let cards = cards(models);
    let tables: Vec<Table> = models
        .iter()
        .zip(&cards)
        .map(|(model, (id, _))| Table { id: id.clone(), model })
        .collect();
    for (table, (_, label)) in tables.iter().zip(&cards) {
        let model = table.model;
        let data = json!({"name": model.table, "struct": model.go_type(), "package": model.key.0, "orm": model.orm.name(), "tableName": if model.named { "TableName()" } else { "naming" }});
        if emitter
            .entity("table", table.id.clone(), label, data, declared(&model.source, model.line))
            .is_none()
        {
            continue;
        }
        for item in &model.columns {
            column(&mut emitter, table, item);
        }
        let keys: Vec<String> = model
            .columns
            .iter()
            .filter(|column| column.primary_key)
            .map(|column| column.name.clone())
            .collect();
        if !keys.is_empty() {
            emitter.constraint(table, Constraint::primary_key(&keys), declared(&model.source, model.line));
        }
        for item in &model.indexes {
            index(&mut emitter, table, item);
        }
    }
    let by_key: BTreeMap<&crate::model::Key, &Table> = tables.iter().map(|table| (&table.model.key, table)).collect();
    let mut keyed: BTreeSet<(String, String)> = BTreeSet::new();
    for table in &tables {
        for item in &table.model.associations {
            keyed.extend(association(&mut emitter, table, item, &by_key));
        }
    }
    if infer {
        // Of two given one name, or renamed to one, the later.
        let given: BTreeMap<&str, &Table> = tables.iter().map(|table| (table.model.given.as_str(), table)).collect();
        let renamed: BTreeMap<&str, &Table> = tables.iter().map(|table| (table.model.table.as_str(), table)).collect();
        for table in &tables {
            for item in table.model.columns.iter().filter(|column| !column.primary_key) {
                if keyed.contains(&(table.id.clone(), item.name.clone())) {
                    continue;
                }
                let Some(target) = named_table(&item.name, &given, &renamed) else {
                    continue;
                };
                let Some(reference) = target.model.key_column() else {
                    continue;
                };
                let mut extra = Map::new();
                extra.insert("inferred".into(), json!(true));
                let key = foreign_key(
                    std::slice::from_ref(&item.name),
                    target,
                    std::slice::from_ref(&reference.name),
                    extra,
                );
                let origin = declared(&item.source, item.line).with_confidence(Confidence::Derived);
                emitter.foreign_key(table, key, origin);
            }
        }
    }
    emitter.finish()
}
