//! The `database/v0` extraction of the models, in the shapes the other schema built-ins write: a `table` per model,
//! a `column` per column, and `constraint`s for primary keys, indexes and foreign keys. A foreign key is a GORM
//! association's, or, where the ORM declares none (xorm never does), a `<table>_id` column's, inferred by its name
//! and marked so.

use crate::model::{Association, Column, Index, Model, Shape};
use crate::naming;
use projections_extractor_sdk::{percent, stable};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The evidence kind of every item: the Go source it was read from.
const EVIDENCE: &str = "go-orm-schema";
/// The suffix of a column a foreign key is inferred for, after the table it names.
const KEY_SUFFIX: &str = "_id";

fn id(kind: &str, parts: &[&str]) -> String {
    format!("{kind}:{}", parts.iter().map(|part| percent(part)).collect::<Vec<_>>().join("/"))
}

/// How sure an item is: read from what the code declares, or inferred from a name.
#[derive(Clone, Copy, PartialEq)]
enum Confidence {
    Declared,
    Inferred,
}

impl Confidence {
    fn name(self) -> &'static str {
        match self {
            Confidence::Declared => "authoritative",
            Confidence::Inferred => "derived",
        }
    }
}

struct Builder {
    entities: Vec<Value>,
    relationships: Vec<Value>,
    ids: BTreeSet<String>,
}

impl Builder {
    #[allow(clippy::too_many_arguments)]
    fn entity(
        &mut self,
        kind: &str,
        identity: String,
        label: &str,
        data: Value,
        source: &str,
        line: usize,
        confidence: Confidence,
    ) -> Option<String> {
        if !self.ids.insert(identity.clone()) {
            return None;
        }
        self.entities.push(json!({
            "id": identity, "kind": kind, "label": label, "data": data, "confidence": confidence.name(),
            "evidence": [{"kind": EVIDENCE, "source": source, "location": {"line": line}}],
        }));
        Some(identity)
    }

    #[allow(clippy::too_many_arguments)]
    fn relationship(
        &mut self,
        kind: &str,
        from: &str,
        to: &str,
        discriminator: &str,
        data: Value,
        source: &str,
        line: usize,
        confidence: Confidence,
    ) {
        let identity = id(kind, &[from, to, discriminator]);
        if !self.ids.insert(identity.clone()) {
            return;
        }
        let mut relationship = json!({
            "id": identity, "kind": kind, "from": from, "to": to, "confidence": confidence.name(),
            "evidence": [{"kind": EVIDENCE, "source": source, "location": {"line": line}}],
        });
        if data.as_object().is_some_and(|data| !data.is_empty()) {
            relationship["data"] = data;
        }
        self.relationships.push(relationship);
    }
}

/// A model's card: its ID and the model.
struct Table<'a> {
    id: String,
    model: &'a Model,
}

impl Table<'_> {
    fn column_id(&self, column: &str) -> String {
        id("column", &[&self.id, column])
    }

    fn has(&self, column: &str) -> bool {
        self.model.columns.iter().any(|item| item.name == column)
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

fn column(builder: &mut Builder, table: &Table, column: &Column) {
    let mut data = Map::new();
    data.insert("table".into(), json!(table.id));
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
    let Some(identity) = builder.entity(
        "column",
        table.column_id(&column.name),
        &column.name,
        Value::Object(data),
        &column.source,
        column.line,
        Confidence::Declared,
    ) else {
        return;
    };
    builder.relationship(
        "contains",
        &table.id,
        &identity,
        "",
        json!({}),
        &column.source,
        column.line,
        Confidence::Declared,
    );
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
    confidence: Confidence,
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
        confidence,
    )?;
    builder.relationship("contains", &table.id, &identity, "", json!({}), source, line, confidence);
    for name in columns.iter().filter(|name| table.has(name)) {
        builder.relationship(
            "constrains",
            &identity,
            &table.column_id(name),
            "",
            json!({}),
            source,
            line,
            confidence,
        );
    }
    Some(identity)
}

fn index(builder: &mut Builder, table: &Table, index: &Index) {
    let kind = if index.unique { "unique" } else { "index" };
    let discriminator = index.name.clone().unwrap_or_else(|| stable(&json!(index.columns)));
    let label = match &index.name {
        Some(name) => format!("{kind} {name} ({})", index.columns.join(", ")),
        None => format!("{kind} ({})", index.columns.join(", ")),
    };
    let mut extra = Map::new();
    if let Some(name) = &index.name {
        extra.insert("name".into(), json!(name));
    }
    constraint(
        builder,
        table,
        kind,
        &discriminator,
        &label,
        &index.columns,
        extra,
        &index.source,
        index.line,
        Confidence::Declared,
    );
}

/// A foreign key from `from`'s `column` to `to`'s `reference`.
#[allow(clippy::too_many_arguments)]
fn foreign_key(
    builder: &mut Builder,
    from: &Table,
    column: &str,
    to: &Table,
    reference: &str,
    extra: Map<String, Value>,
    source: &str,
    line: usize,
    confidence: Confidence,
) {
    let columns = [column.to_owned()];
    let discriminator = format!("{}/{}", stable(&json!(columns)), to.id);
    let mut data = Map::new();
    data.insert("target".into(), json!(to.id));
    data.insert("references".into(), json!([reference]));
    data.extend(extra);
    let label = format!("foreign-key ({column})");
    let Some(identity) = constraint(
        builder,
        from,
        "foreign-key",
        &discriminator,
        &label,
        &columns,
        data,
        source,
        line,
        confidence,
    ) else {
        return;
    };
    builder.relationship("references", &identity, &to.id, "", json!({}), source, line, confidence);
    if from.has(column) && to.has(reference) {
        builder.relationship(
            "foreign-key",
            &from.column_id(column),
            &to.column_id(reference),
            &identity,
            json!({}),
            source,
            line,
            confidence,
        );
    }
}

/// The GORM association's foreign key: on its own table (belongs-to) when it has the key's field, else on the
/// target's (has-one, has-many), as GORM decides; or a many-to-many link through its join table. The `(table,
/// column)` it keys, if any.
fn association(
    builder: &mut Builder,
    owner: &Table,
    association: &Association,
    tables: &BTreeMap<&crate::model::Key, &Table>,
) -> Option<(String, String)> {
    let target = tables.get(&association.target)?;
    let spec = &association.spec;
    let extra = |kind: &str| {
        let mut data = Map::new();
        data.insert("association".into(), json!(format!("{kind} {}", association.field)));
        data
    };
    if let (Shape::Many, Some(join)) = (association.shape, &spec.many_to_many) {
        let (a, b) = if owner.id <= target.id {
            (&owner.id, &target.id)
        } else {
            (&target.id, &owner.id)
        };
        let data = json!({"association": association.field, "joinTable": join});
        builder.relationship(
            "many-to-many",
            a,
            b,
            join,
            data,
            &association.source,
            association.line,
            Confidence::Declared,
        );
        return None;
    }
    let key_field = |model: &Model| model.key_column().map_or_else(|| "ID".to_owned(), |column| column.field.clone());
    let reference = |model: &Model| {
        spec.references
            .as_deref()
            .and_then(|field| model.column_of_field(field))
            .or_else(|| model.key_column())
            .map(|column| column.name.clone())
    };
    // belongs-to: this model holds `<Field><TargetKey>` (or the tag's foreignKey).
    if association.shape == Shape::One {
        let field = spec
            .foreign_key
            .clone()
            .unwrap_or_else(|| format!("{}{}", association.field, key_field(target.model)));
        if let (Some(column), Some(reference)) = (owner.model.column_of_field(&field), reference(target.model)) {
            foreign_key(
                builder,
                owner,
                &column.name,
                target,
                &reference,
                extra("belongs-to"),
                &association.source,
                association.line,
                Confidence::Declared,
            );
            return Some((owner.id.clone(), column.name.clone()));
        }
    }
    // has-one, has-many: the target holds `<Owner><OwnerKey>`.
    let field = spec
        .foreign_key
        .clone()
        .unwrap_or_else(|| format!("{}{}", owner.model.key.1, key_field(owner.model)));
    let (column, reference) = (target.model.column_of_field(&field)?, reference(owner.model)?);
    let kind = if association.shape == Shape::One { "has-one" } else { "has-many" };
    foreign_key(
        builder,
        target,
        &column.name,
        owner,
        &reference,
        extra(kind),
        &association.source,
        association.line,
        Confidence::Declared,
    );
    Some((target.id.clone(), column.name.clone()))
}

/// The table a `<name>_id` column names: one called `<name>`, or GORM's plural of it.
fn named_table<'a>(column: &str, by_name: &BTreeMap<&str, &'a Table<'a>>) -> Option<&'a Table<'a>> {
    let name = column.strip_suffix(KEY_SUFFIX).filter(|name| !name.is_empty())?;
    by_name.get(name).or_else(|| by_name.get(naming::plural(name).as_str())).copied()
}

/// The extraction's entities and relationships.
pub fn extraction(models: &[Model], infer: bool) -> (Vec<Value>, Vec<Value>) {
    let mut builder = Builder {
        entities: vec![],
        relationships: vec![],
        ids: BTreeSet::new(),
    };
    let cards = cards(models);
    let tables: Vec<Table> = models
        .iter()
        .zip(&cards)
        .map(|(model, (id, _))| Table { id: id.clone(), model })
        .collect();
    for (table, (_, label)) in tables.iter().zip(&cards) {
        let model = table.model;
        let data = json!({"name": model.table, "struct": model.go_type(), "package": model.key.0, "orm": model.orm.name(), "tableName": if model.named { "TableName()" } else { "naming" }});
        if builder
            .entity(
                "table",
                table.id.clone(),
                label,
                data,
                &model.source,
                model.line,
                Confidence::Declared,
            )
            .is_none()
        {
            continue;
        }
        for item in &model.columns {
            column(&mut builder, table, item);
        }
        let keys: Vec<String> = model
            .columns
            .iter()
            .filter(|column| column.primary_key)
            .map(|column| column.name.clone())
            .collect();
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
                &model.source,
                model.line,
                Confidence::Declared,
            );
        }
        for item in &model.indexes {
            index(&mut builder, table, item);
        }
    }
    let by_key: BTreeMap<&crate::model::Key, &Table> = tables.iter().map(|table| (&table.model.key, table)).collect();
    let mut keyed: BTreeSet<(String, String)> = BTreeSet::new();
    for table in &tables {
        for item in &table.model.associations {
            keyed.extend(association(&mut builder, table, item, &by_key));
        }
    }
    if infer {
        let by_name: BTreeMap<&str, &Table> = tables.iter().map(|table| (table.model.table.as_str(), table)).collect();
        for table in &tables {
            for item in table.model.columns.iter().filter(|column| !column.primary_key) {
                if keyed.contains(&(table.id.clone(), item.name.clone())) {
                    continue;
                }
                let Some(target) = named_table(&item.name, &by_name) else {
                    continue;
                };
                let Some(reference) = target.model.key_column() else {
                    continue;
                };
                let mut extra = Map::new();
                extra.insert("inferred".into(), json!(true));
                foreign_key(
                    &mut builder,
                    table,
                    &item.name,
                    target,
                    &reference.name,
                    extra,
                    &item.source,
                    item.line,
                    Confidence::Inferred,
                );
            }
        }
    }
    (builder.entities, builder.relationships)
}
