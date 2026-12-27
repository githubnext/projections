//! The built-in's conventions (`inputs.conventions`, `docs/contracts/conventions.md`): data fields from documentation
//! tags, drawn on tables, views, columns and enums. Prisma accepts no attributes of a
//! team's own, so its conventions live in documentation comments: `/// @pii` above a field, `/// @owner payments`
//! above a model.
//!
//! Each convention builds a stage that this library exports ([`tag`]), so a team that outgrows one moves it into a
//! custom extractor of its own without changing the extraction, and adds what a tag can't say as a stage of its own. [`STAGE_CONVENTIONS`](crate::STAGE_CONVENTIONS),
//! in the default composition, runs the definition's.

use crate::extract::{column_id, enum_id, table_id};
use crate::model::Schema;
use crate::{Database, Stage};
use anyhow::Result;
use projections_extractor_conventions::constants::FIELDS;
pub use projections_extractor_conventions::fields::Field;
use projections_extractor_conventions::fields::{self, Kind, Spec};
use projections_extractor_conventions::tags::{self, Tags};
use projections_extractor_conventions::{Unread, pointer, root};

pub use projections_extractor_conventions::Problems;
use serde_json::Value;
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

/// The prefix of the name of the stage each field convention builds.
const STAGE_PREFIX: &str = "prisma-schema/conventions.fields.";

/// The kinds of item a field convention is drawn on, and the data the built-in already draws on each.
pub fn spec() -> Spec {
    Spec {
        kinds: vec![
            Kind {
                name: TABLE,
                drawn: &TABLE_DATA,
            },
            Kind {
                name: VIEW,
                drawn: &TABLE_DATA,
            },
            Kind {
                name: COLUMN,
                drawn: &COLUMN_DATA,
            },
            Kind {
                name: ENUM_KIND,
                drawn: &ENUM_DATA,
            },
        ],
    }
}

/// The definition's field conventions, read and checked: every problem, each at its pointer into the definition.
pub fn read(inputs: &Value) -> Result<Vec<Field>, Problems> {
    let mut problems = Problems::default();
    let mut fields = Vec::new();
    if let Some(sections) = projections_extractor_conventions::sections(inputs, EXTRACTOR, &SECTIONS, &UNREAD, &mut problems)
        && let Some(section) = sections.get(FIELDS)
    {
        fields = fields::read(section, &pointer(&root(), FIELDS), &spec(), &mut problems);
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

/// The stage of a convention: `key` is the documentation tag `tag` (without its `@`) on items of the kinds `on`:
/// `true` for the tag alone, its text when it has one.
pub fn tag(key: &str, on: &[&str], tag: &str) -> Stage {
    stage(Field::tag(key, on, tag))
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
    fields::check(fields, &spec()).map_err(|problems| anyhow::Error::from(problems.invalid()))
}

/// An item a convention is drawn on: its kind, ID and documentation tags.
struct Item {
    kind: &'static str,
    id: String,
    tags: Tags,
}

/// Every item of the kinds in `kinds` a field convention can be drawn on.
fn items(schema: &Schema, kinds: &[&str]) -> Vec<Item> {
    let mut items = Vec::new();
    if kinds.contains(&ENUM_KIND) {
        for (index, enumeration) in schema.enums.iter().enumerate() {
            items.push(Item {
                kind: ENUM_KIND,
                id: enum_id(schema, index),
                tags: tags::tags(&enumeration.docs),
            });
        }
    }
    for model in schema.models.iter().filter(|model| !model.ignored) {
        let kind = if model.view { VIEW } else { TABLE };
        if kinds.contains(&kind) {
            items.push(Item {
                kind,
                id: table_id(model),
                tags: tags::tags(&model.docs),
            });
        }
        if !kinds.contains(&COLUMN) {
            continue;
        }
        for field in model.fields.iter().filter(|field| field.is_column()) {
            items.push(Item {
                kind: COLUMN,
                id: column_id(model, &field.name),
                tags: tags::tags(&field.docs),
            });
        }
    }
    items
}

/// Draws `fields` on the entities they apply to.
fn apply(fields: &[&Field], database: &mut Database) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    let at: HashMap<String, usize> = database
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| Some((entity["id"].as_str()?.to_owned(), index)))
        .collect();
    let kinds: Vec<&str> = fields.iter().flat_map(|field| field.on.iter().map(String::as_str)).collect();
    for item in items(&database.schema, &kinds) {
        let Some(&index) = at.get(&item.id) else {
            continue;
        };
        for field in fields.iter().filter(|field| field.applies(item.kind)) {
            if let Some(value) = field.value(&item.tags) {
                database.entities[index]["data"][&field.key] = value;
            }
        }
    }
    Ok(())
}
