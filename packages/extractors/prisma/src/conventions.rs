//! The built-in's conventions (`inputs.conventions`, `docs/contracts/conventions.md`): data fields from documentation
//! tags (tier 1) or CEL hooks (tier 2), drawn on tables, views, columns and enums. Prisma accepts no attributes of a
//! team's own, so its conventions live in documentation comments: `/// @pii` above a field, `/// @owner payments`
//! above a model.
//!
//! Each convention builds a stage that this library exports ([`tag`], [`hook`]), so a team that outgrows one moves it
//! into a custom extractor of its own without changing the extraction. [`STAGE_CONVENTIONS`](crate::STAGE_CONVENTIONS),
//! in the default composition, runs the definition's.

use crate::extract::{column_id, enum_id, table_id};
use crate::model::{Kind as FieldKind, Model, ModelField, Schema};
use crate::parse::{Arity, Span};
use crate::{Database, Stage};
use anyhow::Result;
use projections_extractor_conventions::constants::FIELDS;
pub use projections_extractor_conventions::fields::Field;
use projections_extractor_conventions::fields::{self, Kind, Source, Spec};
use projections_extractor_conventions::tags::{self, Tags};
use projections_extractor_conventions::{Environment, Scope, Ty, Unread, list, map, pointer, root};

pub use projections_extractor_conventions::{DEFAULT_BUDGET, Meter, Problems};
use serde_json::{Value, json};
use std::collections::HashMap;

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

/// The prefix of the name of the stage each field convention builds.
const STAGE_PREFIX: &str = "prisma-schema/conventions.fields.";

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

/// The stage the field convention `field` builds, named `prisma-schema/conventions.fields.<key>`. It fails, before it
/// draws anything, on a field the definition's conventions couldn't give ([`check_fields`]).
pub fn stage(field: Field) -> Stage {
    let name = format!("{STAGE_PREFIX}{}", field.key);
    Stage::new(&name, move |database| {
        check_fields([&field])?;
        apply(&[&field], database)
    })
}

/// The stage of a tier 1 convention: `key` is the documentation tag `tag` (without its `@`) on items of the kinds `on`:
/// `true` for the tag alone, its text when it has one.
pub fn tag(key: &str, on: &[&str], tag: &str) -> Stage {
    stage(Field::tag(key, on, tag))
}

/// The stage of a tier 2 convention: `key` is the CEL hook `source`'s value on items of the kinds `on`, left out where
/// it is null. `Err` names what's wrong with the hook.
pub fn hook(key: &str, on: &[&str], source: &str) -> Result<Stage, Problems> {
    let environment = Environment::new();
    Field::hook(key, on, source, &spec(&environment)).map(stage)
}

/// The conventions stage of the default pipeline ([`crate::conventions()`]): the conventions `fields`
/// ([`crate::Options::conventions`]), checked as the definition's are ([`check_fields`]), then each applied.
pub(crate) fn run(fields: &[Field], database: &mut Database) -> Result<()> {
    check_fields(fields)?;
    let fields: Vec<&Field> = fields.iter().collect();
    apply(&fields, database)
}

/// That `fields` are ones the definition's conventions could give, as [`read`] checks them: each a data key, given
/// once, drawn on kinds Prisma's conventions draw on that don't already draw it, with a tag's name for a tag.
pub fn check_fields<'f>(fields: impl IntoIterator<Item = &'f Field>) -> Result<()> {
    let environment = Environment::new();
    fields::check(fields, &spec(&environment)).map_err(|problems| anyhow::Error::from(problems.invalid()))
}

/// What an item a convention is drawn on is in the data model.
#[derive(Clone, Copy)]
enum Of {
    Enum(usize),
    Model(usize),
    Field(usize, usize),
}

/// An item a convention is drawn on: its kind, ID, documentation tags, where it is in the model and in the files.
struct Item<'s> {
    kind: &'static str,
    id: String,
    label: String,
    tags: Tags,
    of: Of,
    span: &'s Span,
}

fn model_value(model: &Model) -> Value {
    json!({
        "kind": MODEL_FACT, "id": format!("model:{}", model.name), "name": model.name, "dbName": model.database_name(),
        "view": model.view, "namespace": model.namespace, "docs": model.docs, "tags": tags::json(&tags::tags(&model.docs)),
    })
}

fn field_value(schema: &Schema, model: &Model, field: &ModelField) -> Value {
    let type_name = match &field.kind {
        FieldKind::Enum(index) => schema.enums[*index].name.clone(),
        FieldKind::Scalar(scalar) => scalar.clone(),
        _ => String::new(),
    };
    json!({
        "kind": FIELD_FACT, "id": format!("field:{}.{}", model.name, field.name), "model": format!("model:{}", model.name),
        "name": field.name, "dbName": field.database_name(), "type": type_name,
        "optional": field.arity == Arity::Optional, "list": field.arity == Arity::List,
        "docs": field.docs, "tags": tags::json(&tags::tags(&field.docs)),
    })
}

fn enum_value(schema: &Schema, index: usize) -> Value {
    let enumeration = &schema.enums[index];
    json!({
        "kind": ENUM_FACT, "id": format!("enum:{}", enumeration.name), "name": enumeration.name,
        "dbName": enumeration.database_name(), "namespace": enumeration.namespace,
        "values": enumeration.values.iter().map(|(name, db)| db.as_deref().unwrap_or(name)).collect::<Vec<_>>(),
        "docs": enumeration.docs, "tags": tags::json(&tags::tags(&enumeration.docs)),
    })
}

/// Every item of the kinds in `kinds` a field convention can be drawn on. What its hooks see is built only for a hook,
/// when it runs ([`Values`]).
fn items<'s>(schema: &'s Schema, kinds: &[&str]) -> Vec<Item<'s>> {
    let mut items = Vec::new();
    if kinds.contains(&ENUM_KIND) {
        for (index, enumeration) in schema.enums.iter().enumerate() {
            items.push(Item {
                kind: ENUM_KIND,
                id: enum_id(schema, index),
                label: enumeration.name.clone(),
                tags: tags::tags(&enumeration.docs),
                of: Of::Enum(index),
                span: &enumeration.span,
            });
        }
    }
    for (index, model) in schema.models.iter().enumerate().filter(|(_, model)| !model.ignored) {
        let kind = if model.view { VIEW } else { TABLE };
        if kinds.contains(&kind) {
            items.push(Item {
                kind,
                id: table_id(model),
                label: model.name.clone(),
                tags: tags::tags(&model.docs),
                of: Of::Model(index),
                span: &model.span,
            });
        }
        if !kinds.contains(&COLUMN) {
            continue;
        }
        for (field_index, field) in model.fields.iter().enumerate().filter(|(_, field)| field.is_column()) {
            items.push(Item {
                kind: COLUMN,
                id: column_id(model, &field.name),
                label: format!("{}.{}", model.name, field.name),
                tags: tags::tags(&field.docs),
                of: Of::Field(index, field_index),
                span: &field.span,
            });
        }
    }
    items
}

/// What hooks see, built when one first needs it: a model's value once for all its columns.
struct Values<'s> {
    schema: &'s Schema,
    models: HashMap<usize, Value>,
}

impl Values<'_> {
    /// The variables a hook on `of` sees, without the entity.
    fn of(&mut self, of: Of) -> Vec<(&'static str, Value)> {
        let schema = self.schema;
        let mut model = |index: usize| {
            self.models
                .entry(index)
                .or_insert_with(|| model_value(&schema.models[index]))
                .clone()
        };
        match of {
            Of::Enum(index) => vec![(ENUM, enum_value(schema, index))],
            Of::Model(index) => vec![(MODEL, model(index))],
            Of::Field(index, field) => {
                let value = field_value(schema, &schema.models[index], &schema.models[index].fields[field]);
                vec![(MODEL, model(index)), (FIELD, value)]
            }
        }
    }
}

/// Draws `fields` on the entities they apply to, their hooks charged to the extraction's budget.
fn apply(fields: &[&Field], database: &mut Database) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    let meter = database.budget.clone();
    let at: HashMap<String, usize> = database
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| Some((entity["id"].as_str()?.to_owned(), index)))
        .collect();
    let kinds: Vec<&str> = fields.iter().flat_map(|field| field.on.iter().map(String::as_str)).collect();
    // Before any convention writes, whichever comes first, so a hook never sees another's data.
    if database.drawn.is_none() {
        database.drawn = Some(database.entities.clone());
    }
    let drawn: HashMap<&str, &Value> = database
        .drawn
        .iter()
        .flatten()
        .filter_map(|entity| Some((entity["id"].as_str()?, entity)))
        .collect();
    let mut values = Values {
        schema: &database.schema,
        models: HashMap::new(),
    };
    for item in items(&database.schema, &kinds) {
        let Some(&index) = at.get(&item.id) else {
            continue;
        };
        for field in fields.iter().filter(|field| field.applies(item.kind)) {
            let value = match &field.source {
                Source::Tag(_) => field.value(&item.tags, &[], &meter),
                Source::Hook(_) => {
                    let bound = values.of(item.of);
                    let entity = drawn.get(item.id.as_str()).copied().unwrap_or(&Value::Null);
                    let mut variables: Vec<(&str, &Value)> = bound.iter().map(|(name, value)| (*name, value)).collect();
                    variables.push((ENTITY, entity));
                    field.value(&item.tags, &variables, &meter)
                }
            };
            let value = value.map_err(|problems| {
                let file = database.sources.get(item.span.file).map_or("", |(path, _)| path.as_str());
                anyhow::Error::from(problems.failed_on(&format!("{} `{}`", item.kind, item.label), file, item.span.line))
            })?;
            if let Some(value) = value {
                database.entities[index]["data"][&field.key] = value;
            }
        }
    }
    Ok(())
}
