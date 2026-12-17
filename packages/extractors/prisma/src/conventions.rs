//! The built-in's conventions (`inputs.conventions`, `docs/contracts/conventions.md`): data fields from documentation
//! tags (tier 1) or CEL hooks (tier 2), drawn on tables, views, columns and enums. Prisma accepts no attributes of a
//! team's own, so its conventions live in documentation comments: `/// @pii` above a field, `/// @owner payments`
//! above a model.
//!
//! Each convention builds a pass that this library exports ([`tag`], [`hook`]), so a team that outgrows one moves it
//! into a custom extractor of its own without changing the extraction. [`PASS_CONVENTIONS`](crate::PASS_CONVENTIONS),
//! in the default composition, runs the definition's.

use crate::extract::{column_id, enum_id, table_id};
use crate::model::{Kind as FieldKind, Model, ModelField};
use crate::parse::{Arity, Span};
use crate::{Database, Pass};
use anyhow::{Result, anyhow};
use projections_extractor_conventions::constants::FIELDS;
use projections_extractor_conventions::fields::{self, Field, Kind, Spec};
use projections_extractor_conventions::tags::{self, Tags};
use projections_extractor_conventions::{DEFAULT_BUDGET, Environment, Meter, Scope, Ty, Unread, list, map, pointer, root};

pub use projections_extractor_conventions::Problems;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

/// The extractor whose conventions these are, which messages name.
const EXTRACTOR: &str = crate::EXTRACTOR;

/// The sections the built-in reads.
pub const SECTIONS: [&str; 1] = [FIELDS];

/// The shared sections it declines, and why.
pub const UNREAD: [Unread<'static>; 1] = [Unread {
    section: projections_extractor_conventions::constants::NAMING,
    reason: "Prisma names tables and columns only with `@@map` and `@map` and applies no naming strategy, so an unmapped name is the database's own",
}];

/// What a hook sees: `model`, a table's or view's model, and a column's; `field`, a column's field; `enum`, an enum;
/// and `entity`, the item as the built-in draws it.
pub const MODEL: &str = "model";
pub const FIELD: &str = "field";
pub const ENUM: &str = "enum";
pub const ENTITY: &str = "entity";

/// The kinds of item a field convention is drawn on.
pub const TABLE: &str = "table";
pub const VIEW: &str = "view";
pub const COLUMN: &str = "column";
pub const ENUM_KIND: &str = "enum";

/// The data the built-in draws on each kind, which a convention can't replace.
const TABLE_DATA: [&str; 2] = ["namespace", "provider"];
const COLUMN_DATA: [&str; 9] = [
    "table",
    "type",
    "nativeType",
    "databaseType",
    "nullable",
    "list",
    "hasDefault",
    "default",
    "updatedAt",
];
const ENUM_DATA: [&str; 2] = ["values", "namespace"];

/// The `kind` of each value a hook sees.
const MODEL_FACT: &str = "prisma.model";
const FIELD_FACT: &str = "prisma.field";
const ENUM_FACT: &str = "prisma.enum";

/// The prefix of the name of the pass each field convention builds.
const PASS_PREFIX: &str = "conventions.fields.";

fn record(fields: &[(&str, Ty)]) -> Ty {
    Ty::Record(fields.iter().map(|(name, ty)| ((*name).to_owned(), ty.clone())).collect())
}

/// What's common to the documented values a hook sees.
fn documented() -> Vec<(&'static str, Ty)> {
    vec![
        ("kind", Ty::String),
        ("id", Ty::String),
        ("name", Ty::String),
        ("dbName", Ty::String),
        ("docs", list(Ty::String)),
        ("tags", map(Ty::String, Ty::String)),
    ]
}

/// The type of `model`: a `prisma.model`.
pub fn model_type() -> Ty {
    let mut fields = documented();
    fields.extend([("view", Ty::Bool), ("namespace", Ty::String)]);
    record(&fields)
}

/// The type of `field`: a `prisma.field`, its model by ID.
pub fn field_type() -> Ty {
    let mut fields = documented();
    fields.extend([
        ("model", Ty::String),
        ("type", Ty::String),
        ("optional", Ty::Bool),
        ("list", Ty::Bool),
    ]);
    record(&fields)
}

/// The type of `enum`: a `prisma.enum`.
pub fn enum_type() -> Ty {
    let mut fields = documented();
    fields.extend([("namespace", Ty::String), ("values", list(Ty::String))]);
    record(&fields)
}

/// What a hook on each kind sees.
pub fn spec(environment: &Environment) -> Spec<'_> {
    let entity = || Ty::Object("Entity");
    let model = || Scope::default().with(MODEL, model_type()).with(ENTITY, entity());
    Spec {
        kinds: vec![
            Kind {
                name: TABLE,
                drawn: &TABLE_DATA,
                scope: model(),
            },
            Kind {
                name: VIEW,
                drawn: &TABLE_DATA,
                scope: model(),
            },
            Kind {
                name: COLUMN,
                drawn: &COLUMN_DATA,
                scope: model().with(FIELD, field_type()),
            },
            Kind {
                name: ENUM_KIND,
                drawn: &ENUM_DATA,
                scope: Scope::default().with(ENUM, enum_type()).with(ENTITY, entity()),
            },
        ],
        environment,
    }
}

/// The definition's field conventions, read and checked: every problem, each at its pointer into the definition.
pub fn read(inputs: &Value) -> Result<Vec<Field>, Problems> {
    let mut problems = Problems::default();
    let environment = Environment::new();
    let mut fields = Vec::new();
    if let Some(sections) = projections_extractor_conventions::sections(inputs, EXTRACTOR, &SECTIONS, &UNREAD, &mut problems)
        && let Some(section) = sections.get(FIELDS)
    {
        fields = fields::read(section, &pointer(&root(), FIELDS), &spec(&environment), &mut problems);
    }
    problems.or(fields)
}

/// Checks the definition's conventions when it loads: `Err` names every problem.
pub fn check(inputs: &Value) -> Result<(), Problems> {
    read(inputs).map(|_| ())
}

/// The pass the field convention `field` builds, named `conventions.fields.<key>`.
pub fn pass(field: Field) -> Pass {
    let name = format!("{PASS_PREFIX}{}", field.key);
    Pass::new(&name, move |database| apply(&[&field], database, &Meter::new(DEFAULT_BUDGET)))
}

/// The pass of a tier 1 convention: `key` is the documentation tag `tag` (without its `@`) on items of the kinds `on`:
/// `true` for the tag alone, its text when it has one.
pub fn tag(key: &str, on: &[&str], tag: &str) -> Pass {
    pass(Field::tag(key, on, tag))
}

/// The pass of a tier 2 convention: `key` is the CEL hook `source`'s value on items of the kinds `on`, left out where
/// it is null. `Err` names what's wrong with the hook.
pub fn hook(key: &str, on: &[&str], source: &str) -> Result<Pass, Problems> {
    let environment = Environment::new();
    Field::hook(key, on, source, &spec(&environment)).map(pass)
}

/// The conventions pass of the default composition: the definition's conventions, read again and each applied.
pub(crate) fn run(database: &mut Database) -> Result<()> {
    let inputs = &database.cx.definition()["inputs"];
    let fields = read(inputs).map_err(|problems| anyhow!("{problems}"))?;
    let fields: Vec<&Field> = fields.iter().collect();
    apply(&fields, database, &Meter::new(DEFAULT_BUDGET))
}

/// An item a convention is drawn on: its kind, ID, documentation, the values its hooks see and where it is written.
struct Item {
    kind: &'static str,
    id: String,
    label: String,
    tags: Tags,
    variables: Vec<(&'static str, Value)>,
    span: Span,
}

fn model_value(model: &Model) -> Value {
    json!({
        "kind": MODEL_FACT, "id": format!("model:{}", model.name), "name": model.name, "dbName": model.database_name(),
        "view": model.view, "namespace": model.namespace, "docs": model.docs, "tags": tags::json(&tags::tags(&model.docs)),
    })
}

fn field_value(model: &Model, field: &ModelField, type_name: &str) -> Value {
    json!({
        "kind": FIELD_FACT, "id": format!("field:{}.{}", model.name, field.name), "model": format!("model:{}", model.name),
        "name": field.name, "dbName": field.database_name(), "type": type_name,
        "optional": field.arity == Arity::Optional, "list": field.arity == Arity::List,
        "docs": field.docs, "tags": tags::json(&tags::tags(&field.docs)),
    })
}

/// Every item a field convention can be drawn on, with what its hooks see.
fn items(database: &Database) -> Vec<Item> {
    let schema = &database.schema;
    let mut items = Vec::new();
    for (index, enumeration) in schema.enums.iter().enumerate() {
        let value = json!({
            "kind": ENUM_FACT, "id": format!("enum:{}", enumeration.name), "name": enumeration.name,
            "dbName": enumeration.database_name(), "namespace": enumeration.namespace,
            "values": enumeration.values.iter().map(|(name, db)| db.as_deref().unwrap_or(name)).collect::<Vec<_>>(),
            "docs": enumeration.docs, "tags": tags::json(&tags::tags(&enumeration.docs)),
        });
        items.push(Item {
            kind: ENUM_KIND,
            id: enum_id(schema, index),
            label: enumeration.name.clone(),
            tags: tags::tags(&enumeration.docs),
            variables: vec![(ENUM, value)],
            span: enumeration.span,
        });
    }
    for model in schema.models.iter().filter(|model| !model.ignored) {
        let kind = if model.view { VIEW } else { TABLE };
        items.push(Item {
            kind,
            id: table_id(model),
            label: model.name.clone(),
            tags: tags::tags(&model.docs),
            variables: vec![(MODEL, model_value(model))],
            span: model.span,
        });
        for field in model.fields.iter().filter(|field| field.is_column()) {
            let type_name = match &field.kind {
                FieldKind::Scalar(scalar) => scalar.clone(),
                FieldKind::Enum(index) => schema.enums[*index].name.clone(),
                _ => continue,
            };
            items.push(Item {
                kind: COLUMN,
                id: column_id(model, &field.name),
                label: format!("{}.{}", model.name, field.name),
                tags: tags::tags(&field.docs),
                variables: vec![(MODEL, model_value(model)), (FIELD, field_value(model, field, &type_name))],
                span: field.span,
            });
        }
    }
    items
}

/// Draws `fields` on the entities they apply to, their hooks charged to `meter`.
fn apply(fields: &[&Field], database: &mut Database, meter: &Arc<Meter>) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    let at: HashMap<String, usize> = database
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| Some((entity["id"].as_str()?.to_owned(), index)))
        .collect();
    for item in items(database) {
        let Some(&index) = at.get(&item.id) else {
            continue;
        };
        for field in fields.iter().filter(|field| field.applies(item.kind)) {
            let entity = database.entities[index].clone();
            let mut variables: Vec<(&str, &Value)> = item.variables.iter().map(|(name, value)| (*name, value)).collect();
            variables.push((ENTITY, &entity));
            let value = field.value(&item.tags, &variables, meter).map_err(|problems| {
                let file = database.sources.get(item.span.file).map_or("", |(path, _)| path.as_str());
                anyhow!("{problems} (on {} `{}`, {file}:{})", item.kind, item.label, item.span.line)
            })?;
            if let Some(value) = value {
                database.entities[index]["data"][&field.key] = value;
            }
        }
    }
    Ok(())
}
