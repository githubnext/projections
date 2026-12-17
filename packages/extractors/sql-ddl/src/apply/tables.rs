//! `CREATE TABLE`, `ALTER TABLE` and the renames: tables, their columns and the changes made to them.

use super::columns::Declared;
use super::{Applier, constraint_item};
use crate::schema::{Constraint, Origin, Table};
use crate::script::Comment;
use crate::values::object;
use serde_json::{Map, Value, json};
use sqlparser::ast::{
    AlterTable, AlterTableOperation, CommentDef, CreateTable, CreateTableOptions, Expr, RenameTableNameKind, SqlOption, SqliteTableOption,
    Value as Literal,
};
use sqlparser::tokenizer::Location;

/// The options of `CREATE TABLE`: `temporary`, `unlogged`, SQLite's `withoutRowid` and `strict`, and MySQL's charset,
/// collation and comment, as data;
/// the rest, as written, as settings. MySQL's `AUTO_INCREMENT=` counter is left out: it changes with the rows.
fn table_options(create: &CreateTable) -> (Map<String, Value>, Vec<String>) {
    let mut data = Map::new();
    for (key, set) in [("temporary", create.temporary), ("unlogged", create.unlogged)] {
        if set {
            data.insert(key.into(), json!(true));
        }
    }
    let text = |value: &Expr| match value {
        Expr::Value(value) => match &value.value {
            Literal::SingleQuotedString(s) | Literal::DoubleQuotedString(s) => s.clone(),
            other => other.to_string(),
        },
        other => other.to_string(),
    };
    let comment = |comment: &CommentDef| match comment {
        CommentDef::WithEq(text) | CommentDef::WithoutEq(text) => json!(text),
    };
    let mut rest = Vec::new();
    let options = match &create.table_options {
        CreateTableOptions::Plain(options) => options.as_slice(),
        _ => &[],
    };
    for option in options {
        match option {
            SqlOption::Comment(text) => {
                data.insert("comment".into(), comment(text));
            }
            SqlOption::KeyValue { key, value } => match key.to_string().to_ascii_uppercase().as_str() {
                "DEFAULT CHARSET" | "CHARSET" | "DEFAULT CHARACTER SET" | "CHARACTER SET" => {
                    data.insert("charset".into(), json!(text(value)));
                }
                "DEFAULT COLLATE" | "COLLATE" => {
                    data.insert("collation".into(), json!(text(value)));
                }
                "AUTO_INCREMENT" => {}
                _ => rest.push(format!("{key}={value}")),
            },
            // `ENGINE=InnoDB`, as mysqldump writes it.
            SqlOption::NamedParenthesizedList(list) if list.values.is_empty() && list.name.is_some() => {
                rest.push(format!(
                    "{}={}",
                    list.key,
                    list.name.as_ref().map(|name| name.value.as_str()).unwrap_or_default()
                ));
            }
            _ => rest.push(option.to_string()),
        }
    }
    if let Some(text) = &create.comment {
        data.insert("comment".into(), comment(text));
    }
    for option in &create.sqlite_table_options.options {
        let key = match option {
            SqliteTableOption::WithoutRowid => "withoutRowid",
            SqliteTableOption::Strict => "strict",
        };
        data.insert(key.into(), json!(true));
    }
    (data, rest)
}

fn location(line: usize, column: usize) -> Location {
    Location::new(u64::try_from(line).unwrap_or_default(), u64::try_from(column).unwrap_or_default())
}

fn before(a: Location, b: Location) -> bool {
    (a.line, a.column) < (b.line, b.column)
}

/// A table's primary key on `columns`, unnamed.
pub(super) fn primary(columns: Vec<String>, origin: Origin) -> Constraint {
    Constraint {
        kind: "primary-key",
        name: None,
        columns,
        origin,
        data: Map::new(),
    }
}

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    /// The comments of each item `items` of a list that opens at `open` and closes at `close`: one after an item on its
    /// last line is the item's, and one on a line of its own the next item's.
    fn item_comments(&self, items: &[(usize, usize)], open: usize, close: usize) -> Vec<Vec<String>> {
        let tokens = &self.tokens().tokens;
        let mut found = vec![Vec::new(); items.len()];
        let (start, end) = (tokens[open].span.end, tokens[close].span.start);
        let inside = self.statement.comments.iter().filter(|c: &&Comment| {
            let at = location(c.line, c.column);
            before(start, at) && before(at, end)
        });
        for comment in inside {
            let at = location(comment.line, comment.column);
            let trailing = items.iter().position(|(_, last)| {
                let last = tokens[last.saturating_sub(1)].span.end;
                usize::try_from(last.line).ok() == Some(comment.line) && before(last, at)
            });
            let leading = || items.iter().position(|(first, _)| before(at, tokens[*first].span.start));
            if let Some(item) = trailing.or_else(leading) {
                found[item].push(comment.text.clone());
            }
        }
        found
    }

    pub(super) fn create_table(&mut self, create: &CreateTable) -> bool {
        let name = object(&create.name);
        if self.excluded(&name) {
            return true;
        }
        if create.query.is_some() || create.like.is_some() || create.clone.is_some() {
            return false;
        }
        let tokens = self.tokens();
        let line = tokens.line();
        if self.schema.find(&name).is_some() {
            if create.if_not_exists {
                return true;
            }
            self.note(
                line,
                format!("creates table {name}, which already exists; the new definition replaces it"),
            );
            self.drop_table(&name);
        }
        // The list's items as written, to give back each expression's own text.
        let list = tokens.open(0, tokens.len()).and_then(|open| Some((open, tokens.closing(open)?)));
        let items = list.map(|(open, close)| tokens.items(open + 1, close)).unwrap_or_default();
        let mut comments = match list {
            Some((open, close)) => self.item_comments(&items, open, close),
            None => vec![],
        };
        comments.resize(items.len(), vec![]);
        let dialect = self.dialect;
        let (mut column_items, mut constraint_items) = (Vec::new(), Vec::new());
        for (item, comments) in items.into_iter().zip(comments) {
            match constraint_item(tokens, item.0, dialect) {
                true => constraint_items.push(item),
                false => column_items.push((item, comments)),
            }
        }
        let aligned = column_items.len() == create.columns.len() && constraint_items.len() == create.constraints.len();
        let (data, settings) = table_options(create);
        let mut table = Table {
            name: name.clone(),
            origin: self.origin(line),
            data,
            settings,
            comments: self.statement.leading().iter().map(|c| c.text.clone()).collect(),
            ..Table::default()
        };
        let mut declared = Declared::default();
        for (at, definition) in create.columns.iter().enumerate() {
            let item = column_items.get(at).filter(|_| aligned);
            let mut column = self.column(definition, item.map(|(range, _)| *range), &mut declared);
            column.comments = item.map(|(_, comments)| comments.clone()).unwrap_or_default();
            table.columns.push(column);
        }
        table.constraints = declared.add_keys(self, &name);
        // A key declared on its column: `id ... PRIMARY KEY`.
        let keys: Vec<String> = table.columns.iter().filter(|c| c.primary_key).map(|c| c.name.clone()).collect();
        if !keys.is_empty() {
            table.constraints.insert(0, primary(keys, table.origin.clone()));
        }
        self.schema.tables.push(table);
        let mut read = true;
        for (at, constraint) in create.constraints.iter().enumerate() {
            let item = constraint_items.get(at).copied().filter(|_| aligned);
            let line = item.map_or(line, |(start, _)| {
                usize::try_from(tokens.tokens[start].span.start.line).unwrap_or(line)
            });
            read &= self.constraint(&name, constraint, item, false, line);
        }
        read
    }

    pub(super) fn alter_table(&mut self, alter: &AlterTable) -> bool {
        let mut table = object(&alter.name);
        if self.excluded(&table) {
            return true;
        }
        if self.schema.find(&table).is_none() {
            return false;
        }
        let tokens = self.tokens();
        let (line, items) = (tokens.line(), tokens.items(0, tokens.len()));
        let aligned = items.len() == alter.operations.len();
        let mut read = true;
        for (at, operation) in alter.operations.iter().enumerate() {
            let item = items.get(at).copied().filter(|_| aligned);
            if !(self.rules.operations)(operation) {
                read = false;
                continue;
            }
            read &= match operation {
                AlterTableOperation::AddConstraint { constraint, not_valid } => self.constraint(&table, constraint, item, *not_valid, line),
                AlterTableOperation::AlterColumn { column_name, op } => self.alter_column(&table, column_name, op, item),
                AlterTableOperation::AddColumn {
                    if_not_exists,
                    column_def,
                    column_position,
                    ..
                } => self.add_column(&table, column_def, *if_not_exists, column_position.as_ref(), item),
                AlterTableOperation::DropColumn {
                    column_names, if_exists, ..
                } => column_names
                    .iter()
                    .all(|name| self.drop_column(&table, &name.value, *if_exists, line)),
                AlterTableOperation::RenameColumn {
                    old_column_name,
                    new_column_name,
                } => self.rename_column(&table, &old_column_name.value, &new_column_name.value),
                AlterTableOperation::RenameTable { table_name } => {
                    let (RenameTableNameKind::As(to) | RenameTableNameKind::To(to)) = table_name;
                    let to = object(to);
                    let renamed = self.rename_table(&table, &to);
                    table = to;
                    renamed
                }
                AlterTableOperation::ChangeColumn {
                    old_name,
                    new_name,
                    data_type,
                    options,
                    column_position,
                } => self.redefine_column(
                    &table,
                    (&old_name.value, &new_name.value),
                    data_type,
                    options,
                    column_position.as_ref(),
                    item,
                ),
                AlterTableOperation::ModifyColumn {
                    col_name,
                    data_type,
                    options,
                    column_position,
                } => self.redefine_column(
                    &table,
                    (&col_name.value, &col_name.value),
                    data_type,
                    options,
                    column_position.as_ref(),
                    item,
                ),
                AlterTableOperation::DropConstraint { name, if_exists, .. } => self.drop_constraint(&table, &name.value, *if_exists, line),
                AlterTableOperation::DropForeignKey { name, .. } | AlterTableOperation::DropIndex { name } => {
                    self.drop_constraint(&table, &name.value, false, line)
                }
                AlterTableOperation::DropPrimaryKey { .. } => self.drop_primary_key(&table),
                AlterTableOperation::RenameConstraint { old_name, new_name } => self.rename_constraint(&old_name.value, &new_name.value),
                AlterTableOperation::OwnerTo { .. } => true,
                _ => false,
            };
        }
        read
    }

    /// Renames a table, and the keys that reference it, which the database keeps pointing at it.
    pub(super) fn rename_table(&mut self, from: &str, to: &str) -> bool {
        if self.excluded(from) {
            return true;
        }
        let Some(table) = self.schema.table_mut(from) else {
            return false;
        };
        table.name = to.to_owned();
        for key in &mut self.schema.foreign_keys {
            if key.from == from {
                key.from = to.to_owned();
            }
            if key.to == from {
                key.to = to.to_owned();
            }
        }
        true
    }

    /// Drops a table or view, with the foreign keys from and to it.
    pub(super) fn drop_table(&mut self, name: &str) -> bool {
        let Some(at) = self.schema.find(name) else {
            return false;
        };
        self.schema.tables.remove(at);
        self.schema.foreign_keys.retain(|key| key.from != name && key.to != name);
        true
    }
}
