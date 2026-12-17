//! The schema so far: the tables, views, keys, indexes, enums and extensions the statements applied declare, each with
//! where it was declared. [`crate::apply`] changes it a statement at a time; [`crate::model`] draws it.

use crate::script::Statement;
use serde_json::{Map, Value};
use sqlparser::ast::{DataType, Expr};
use std::collections::BTreeMap;

/// Where something was declared: the file and the line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub source: String,
    pub line: usize,
}

impl Origin {
    pub fn new(source: &str, line: usize) -> Self {
        Origin {
            source: source.to_owned(),
            line,
        }
    }
}

/// A column's default: its expression, and its text as the file writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Default {
    pub expr: Expr,
    pub text: String,
}

/// How the database fills a column it isn't given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    /// A sequence's next value: PostgreSQL's `serial` and `DEFAULT nextval(...)`.
    Sequence,
    /// `GENERATED ... AS IDENTITY`.
    Identity,
    /// MySQL's `AUTO_INCREMENT` and SQLite's `AUTOINCREMENT`.
    AutoIncrement,
}

/// A generated column's expression, as written, and whether it is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    pub expression: String,
    pub stored: bool,
}

#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub origin: Origin,
    /// Its type, as the parser reads it.
    pub data_type: DataType,
    pub nullable: bool,
    pub primary_key: bool,
    pub default: Option<Default>,
    pub identity: Option<Identity>,
    pub generated: Option<Generated>,
    /// `comment` and `collation`, and whatever a pass adds.
    pub options: Map<String, Value>,
    /// The comments beside it in its table's list: on the lines above it, and after it on its own line.
    pub comments: Vec<String>,
}

/// A key, index or check: `primary-key`, `unique`, `index`, `check` or `exclusion`.
#[derive(Clone, Debug)]
pub struct Constraint {
    pub kind: &'static str,
    pub name: Option<String>,
    pub columns: Vec<String>,
    pub origin: Origin,
    /// `expression`, `where`, `using`, `include`, `notValid`, `deferrable`, `nullsNotDistinct`, `indexType`, and
    /// `order`, `opclass` and `length`, each by column.
    pub data: Map<String, Value>,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub name: String,
    pub origin: Origin,
    pub view: bool,
    pub columns: Vec<Column>,
    pub constraints: Vec<Constraint>,
    /// `comment`, `charset`, `collation`, `temporary`, `unlogged`, `withoutRowid` and `strict`, or a view's `definition`
    /// and `materialized`.
    pub data: Map<String, Value>,
    /// The table's other options, as written: `ENGINE=InnoDB`.
    pub settings: Vec<String>,
    /// The comments on the lines above the statement that created it.
    pub comments: Vec<String>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    pub fn column_mut(&mut self, name: &str) -> Option<&mut Column> {
        self.columns.iter_mut().find(|c| c.name == name)
    }

    /// The columns of its primary key, if it has one.
    pub fn primary_key(&self) -> Option<&Constraint> {
        self.constraints.iter().find(|c| c.kind == "primary-key")
    }
}

#[derive(Clone, Debug)]
pub struct ForeignKey {
    pub name: Option<String>,
    pub from: String,
    pub to: String,
    pub columns: Vec<String>,
    /// The referenced columns; empty until [`Schema::finish`] when the key names none (the referenced table's primary
    /// key), and still empty when the referenced table isn't known.
    pub references: Vec<String>,
    pub on_delete: Option<&'static str>,
    pub on_update: Option<&'static str>,
    pub origin: Origin,
    /// `notValid` and `deferrable`.
    pub data: Map<String, Value>,
}

/// An enum type or an extension.
#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    pub origin: Origin,
    /// An enum's `values`.
    pub data: Map<String, Value>,
}

/// A statement that wasn't applied: where it is, its first line and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub origin: Origin,
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Default)]
pub struct Schema {
    pub tables: Vec<Table>,
    pub foreign_keys: Vec<ForeignKey>,
    pub enums: Vec<Named>,
    pub extensions: Vec<Named>,
    /// Statements not applied, in the order they were read.
    pub skipped: Vec<Skipped>,
    /// What applying left in doubt: a table created again, a column dropped that doesn't exist.
    pub notes: Vec<String>,
}

impl Schema {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.tables.iter().position(|t| t.name == name)
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    pub fn table_mut(&mut self, name: &str) -> Option<&mut Table> {
        self.tables.iter_mut().find(|t| t.name == name)
    }

    /// Lists `statement`, of the file `source`, as not applied.
    pub fn skip(&mut self, statement: &Statement, source: &str) {
        self.skipped.push(Skipped {
            origin: Origin::new(source, statement.line()),
            text: statement.tokens.first_line().to_owned(),
            kind: statement.kind(),
        });
    }

    /// Fills in each foreign key that names no columns with its referenced table's primary key, once every statement
    /// is applied: a key may reference a table declared after it.
    pub fn finish(&mut self) {
        let tables = &self.tables;
        for key in self.foreign_keys.iter_mut().filter(|key| key.references.is_empty()) {
            if let Some(primary) = tables.iter().find(|t| t.name == key.to).and_then(Table::primary_key) {
                key.references = primary.columns.clone();
            }
        }
    }

    /// The note that says how many statements weren't applied, of which kinds: `3 statements aren't read (1 ALTER
    /// TABLE, 2 CREATE FUNCTION); metadata.skipped lists each.`
    pub fn unread(&self) -> Option<String> {
        if self.skipped.is_empty() {
            return None;
        }
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for skipped in &self.skipped {
            *kinds.entry(&skipped.kind).or_default() += 1;
        }
        let kinds: Vec<String> = kinds.iter().map(|(kind, count)| format!("{count} {kind}")).collect();
        let count = self.skipped.len();
        let statements = if count == 1 { "statement isn't" } else { "statements aren't" };
        Some(format!(
            "{count} {statements} read ({}); metadata.skipped lists each.",
            kinds.join(", ")
        ))
    }
}
