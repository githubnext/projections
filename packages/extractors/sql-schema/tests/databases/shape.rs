//! Shape: a schema as either side reads it, before it's normalized; [`Shape::facts`] brings it to [`Facts`] the same
//! way for both, so the model and a database are compared by the same paths.

use crate::expressions::{canonical, canonical_list};
use crate::facts::{Facts, NAME, action, identifier, postgres_type, qualified, spelled};

/// The database engine a schema is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Postgres,
    Sqlite,
}

impl Engine {
    /// The engine's name, as the known divergences name it.
    pub fn name(self) -> &'static str {
        match self {
            Engine::Postgres => "postgresql",
            Engine::Sqlite => "sqlite",
        }
    }
}

#[derive(Default, Debug)]
pub struct Shape {
    pub tables: Vec<Table>,
    pub indexes: Vec<Index>,
    pub checks: Vec<Check>,
    pub foreign_keys: Vec<ForeignKey>,
    pub enums: Vec<Enum>,
}

#[derive(Debug)]
pub struct Table {
    pub name: String,
    /// `table`, `view` or `materialized view`.
    pub kind: &'static str,
    pub columns: Vec<Column>,
}

#[derive(Debug)]
pub struct Column {
    pub name: String,
    /// As written (the model) or as the database writes it.
    pub data_type: String,
    pub nullable: bool,
    pub default: Option<String>,
    /// Filled by the database: a serial's sequence, an identity, SQLite's `AUTOINCREMENT`.
    pub auto: bool,
    /// A generated column's expression (`None` when the side can't say it), and whether it's stored.
    pub generated: Option<(Option<String>, bool)>,
}

/// A primary key, a unique key or index, or another index.
#[derive(Debug)]
pub struct Index {
    pub table: String,
    /// `primary-key`, `unique` or `index`.
    pub kind: &'static str,
    pub name: Option<String>,
    /// Each column, and whether it's in descending order.
    pub columns: Vec<(String, bool)>,
    /// An expression index's column list, as one expression.
    pub expression: Option<String>,
    pub predicate: Option<String>,
    /// Its access method when it isn't the default (B-tree).
    pub using: Option<String>,
    pub nulls_not_distinct: bool,
}

#[derive(Debug)]
pub struct Check {
    pub table: String,
    pub name: Option<String>,
    pub expression: String,
    pub not_valid: bool,
}

#[derive(Debug)]
pub struct ForeignKey {
    pub table: String,
    pub name: Option<String>,
    pub columns: Vec<String>,
    pub target: String,
    pub references: Vec<String>,
    pub on_delete: Option<String>,
    pub on_update: Option<String>,
    pub not_valid: bool,
}

#[derive(Debug)]
pub struct Enum {
    pub name: String,
    pub values: Vec<String>,
}

/// `yes` for a flag that holds.
const YES: &str = "yes";

fn names(names: &[String]) -> String {
    names.iter().map(|name| identifier(name)).collect::<Vec<_>>().join(", ")
}

impl Shape {
    /// The facts this schema states, in `engine`.
    pub fn facts(&self, engine: Engine) -> Facts {
        let mut facts = Facts::default();
        for item in &self.enums {
            facts.set(format!("enum {}", qualified(&item.name)), item.values.join(", "));
        }
        for table in &self.tables {
            let name = qualified(&table.name);
            facts.set(name.clone(), table.kind);
            if table.kind != "table" {
                continue;
            }
            let columns: Vec<String> = table.columns.iter().map(|column| column.name.clone()).collect();
            facts.set(format!("{name} / columns"), names(&columns));
            for column in &table.columns {
                let data_type = match engine {
                    Engine::Postgres => postgres_type(&column.data_type),
                    Engine::Sqlite => spelled(&column.data_type),
                };
                let at = facts.set(format!("{name} / column {}", identifier(&column.name)), data_type);
                facts.set(format!("{at} / nullable"), if column.nullable { YES } else { "no" });
                if let Some(default) = &column.default {
                    facts.set(format!("{at} / default"), canonical(default, engine));
                }
                if column.auto {
                    facts.set(format!("{at} / auto"), YES);
                }
                if let Some((generated, stored)) = &column.generated {
                    let how = if *stored { "stored" } else { "virtual" };
                    let value = generated
                        .as_deref()
                        .map_or_else(|| how.to_owned(), |e| format!("{} {how}", canonical(e, engine)));
                    facts.set(format!("{at} / generated"), value);
                }
            }
        }
        for index in &self.indexes {
            let covers = match &index.expression {
                Some(text) => format!("({})", canonical_list(text, engine)),
                None => index
                    .columns
                    .iter()
                    .map(|(column, descending)| match descending {
                        true => format!("{} desc", identifier(column)),
                        false => identifier(column),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            let table = qualified(&index.table);
            let mut path = match index.kind {
                "primary-key" => format!("{table} / primary key"),
                kind => format!("{table} / {kind} ({covers})"),
            };
            if let Some(predicate) = &index.predicate {
                path = format!("{path} where {}", canonical(predicate, engine));
            }
            // A primary key is its columns; their order is its index's, which a rowid key has none of.
            let value = match index.kind {
                "primary-key" => names(&index.columns.iter().map(|(column, _)| column.clone()).collect::<Vec<_>>()),
                kind => kind.to_owned(),
            };
            let path = facts.set(path, value);
            name(&mut facts, &path, index.name.as_deref());
            if let Some(using) = &index.using {
                facts.set(format!("{path} / using"), using.to_lowercase());
            }
            if index.nulls_not_distinct {
                facts.set(format!("{path} / nulls not distinct"), YES);
            }
        }
        for check in &self.checks {
            let path = format!("{} / check {}", qualified(&check.table), canonical(&check.expression, engine));
            let path = facts.set(path, "check");
            name(&mut facts, &path, check.name.as_deref());
            if check.not_valid {
                facts.set(format!("{path} / not valid"), YES);
            }
        }
        for key in &self.foreign_keys {
            let path = format!(
                "{} / foreign key ({}) references {} ({})",
                qualified(&key.table),
                names(&key.columns),
                qualified(&key.target),
                names(&key.references)
            );
            let path = facts.set(path, "foreign key");
            name(&mut facts, &path, key.name.as_deref());
            facts.set(format!("{path} / on delete"), action(key.on_delete.as_deref()));
            facts.set(format!("{path} / on update"), action(key.on_update.as_deref()));
            if key.not_valid {
                facts.set(format!("{path} / not valid"), YES);
            }
        }
        facts
    }
}

/// The name fact of the item at `path`, when the side names it.
fn name(facts: &mut Facts, path: &str, name: Option<&str>) {
    if let Some(name) = name {
        facts.set(format!("{path}{NAME}"), identifier(name));
    }
}
