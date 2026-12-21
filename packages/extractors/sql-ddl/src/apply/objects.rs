//! `COMMENT ON`, views, enum types and `DROP`: comments, views, enums and what drops them.

use super::Applier;
use crate::schema::{Named, Table};
use crate::values::object;
use serde_json::{Map, Value, json};
use sqlparser::ast::{
    AlterType, AlterTypeAddValuePosition, AlterTypeOperation, CommentObject, CreateView, DataType, ObjectName, ObjectNamePart, ObjectType,
};
use sqlparser::keywords::Keyword;

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    pub(super) fn comment(&mut self, object_type: &CommentObject, name: &ObjectName, comment: Option<&str>) -> bool {
        let comment = comment.map_or(Value::Null, |c| json!(c));
        match object_type {
            CommentObject::Table | CommentObject::View | CommentObject::MaterializedView => {
                let name = self.name(name);
                if self.excluded(&name) {
                    return true;
                }
                let Some(table) = self.schema.table_mut(&name) else { return false };
                table.data.insert("comment".into(), comment);
                true
            }
            CommentObject::Column => {
                let Some((ObjectNamePart::Identifier(column), table)) = name.0.split_last() else {
                    return false;
                };
                let table = self.name(&ObjectName(table.to_vec()));
                if self.excluded(&table) {
                    return true;
                }
                let column = self.schema.table_mut(&table).and_then(|t| t.column_mut(&column.value));
                let Some(column) = column else { return false };
                column.options.insert("comment".into(), comment);
                true
            }
            CommentObject::Index => {
                let Some((table, at)) = self.index_named(&self.name(name), None) else {
                    return false;
                };
                self.schema.tables[table].constraints[at].data.insert("comment".into(), comment);
                true
            }
            CommentObject::Type => {
                let name = object(name);
                let Some(item) = self.schema.enums.iter_mut().find(|e| e.name == name) else {
                    return false;
                };
                item.data.insert("comment".into(), comment);
                true
            }
            _ => false,
        }
    }

    pub(super) fn create_view(&mut self, view: &CreateView) -> bool {
        let tokens = self.tokens();
        let Some(at) = tokens.find_keyword(0, tokens.len(), Keyword::AS) else {
            return false;
        };
        let mut end = tokens.len();
        // pg_dump's `WITH NO DATA` after a materialized view's query.
        while end > at + 1 && (tokens.keyword(end - 1, Keyword::DATA) || tokens.keyword(end - 1, Keyword::NO)) {
            end -= 1;
        }
        if end < tokens.len() && tokens.keyword(end - 1, Keyword::WITH) {
            end -= 1;
        } else {
            end = tokens.len();
        }
        let mut data = Map::from_iter([("definition".to_owned(), json!(tokens.text(at + 1, end - 1).trim()))]);
        if view.materialized {
            data.insert("materialized".into(), json!(true));
        }
        let name = self.name(&view.name);
        let line = tokens.line();
        if self.schema.find(&name).is_some() {
            if view.if_not_exists {
                return true;
            }
            if !view.or_replace {
                self.note(
                    line,
                    format!("creates view {name}, which already exists; the new definition replaces it"),
                );
            }
            self.drop_table(&name);
        }
        let comments = self.statement.leading().iter().map(|c| c.text.clone()).collect();
        self.schema.tables.push(Table {
            name,
            origin: self.origin(line),
            view: true,
            data,
            comments,
            ..Table::default()
        });
        true
    }

    /// `CREATE SEQUENCE`: a sequence, listed in `metadata.sequences`.
    pub(super) fn create_sequence(&mut self, name: &ObjectName, if_not_exists: bool) {
        let (name, line) = (self.name(name), self.tokens().line());
        if self.schema.sequences.iter().any(|s| self.schema.same(&s.name, &name)) {
            if !if_not_exists {
                self.note(line, format!("creates sequence {name}, which already exists"));
            }
            return;
        }
        let origin = self.origin(line);
        self.schema.sequences.push(Named {
            name,
            origin,
            data: Map::new(),
        });
    }

    pub(super) fn create_enum(&mut self, written: &ObjectName, values: &[&str]) {
        let (name, line) = (object(written), self.tokens().line());
        if let Some(at) = self.schema.enums.iter().position(|e| e.name == name) {
            self.note(
                line,
                format!("creates type {name}, which already exists; the new definition replaces it"),
            );
            self.schema.enums.remove(at);
        }
        let origin = self.origin(line);
        let mut data = Map::from_iter([("values".to_owned(), json!(values))]);
        // From the identifiers as written: the flattened name loses their quotes, so `billing."invoice.state"` is in
        // `billing`. A rename keeps the type in its schema, and so its namespace.
        if let Some(namespace) = enum_namespace(written) {
            data.insert("namespace".into(), json!(namespace));
        }
        self.schema.enums.push(Named { name, origin, data });
    }

    /// `ALTER TYPE`: an enum's value added or renamed, or the enum renamed with the columns of its type.
    pub(super) fn alter_type(&mut self, alter: &AlterType) -> bool {
        let name = object(&alter.name);
        let Some(item) = self.schema.enums.iter_mut().find(|e| e.name == name) else {
            return false;
        };
        let mut values: Vec<String> = item.data["values"]
            .as_array()
            .map(|values| values.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        match &alter.operation {
            AlterTypeOperation::AddValue(add) => {
                if values.contains(&add.value.value) {
                    return true;
                }
                let at = match &add.position {
                    Some(AlterTypeAddValuePosition::Before(other)) => values.iter().position(|v| *v == other.value),
                    Some(AlterTypeAddValuePosition::After(other)) => values.iter().position(|v| *v == other.value).map(|at| at + 1),
                    None => None,
                };
                values.insert(at.unwrap_or(values.len()), add.value.value.clone());
            }
            AlterTypeOperation::RenameValue(rename) => {
                for value in values.iter_mut().filter(|v| **v == rename.from.value) {
                    value.clone_from(&rename.to.value);
                }
            }
            AlterTypeOperation::Rename(rename) => {
                // The type stays in its schema: `audit.status` renamed `state` is `audit.state`.
                let to = rename.new_name.value.clone();
                item.name = match name.rsplit_once('.') {
                    Some((schema, _)) => format!("{schema}.{to}"),
                    None => to.clone(),
                };
                for column in self.schema.tables.iter_mut().flat_map(|t| t.columns.iter_mut()) {
                    retype(&mut column.data_type, &name, &to);
                }
                return true;
            }
        }
        item.data.insert("values".into(), json!(values));
        true
    }

    pub(super) fn drop(&mut self, kind: ObjectType, names: &[ObjectName], if_exists: bool, table: Option<&ObjectName>) -> bool {
        let line = self.tokens().line();
        let table = table.map(|table| self.name(table));
        for written in names {
            // A type by the name its columns name it by; anything else as the dialect names it.
            let name = match kind {
                ObjectType::Type => object(written),
                _ => self.name(written),
            };
            let dropped = match kind {
                ObjectType::Table | ObjectType::View | ObjectType::MaterializedView => {
                    if self.excluded(&name) {
                        continue;
                    }
                    self.drop_table(&name)
                }
                ObjectType::Index => {
                    self.drop_index(&name, table.as_deref(), if_exists, line);
                    continue;
                }
                ObjectType::Type => {
                    let before = self.schema.enums.len();
                    self.schema.enums.retain(|e| e.name != name);
                    self.schema.enums.len() != before
                }
                ObjectType::Sequence => {
                    let before = self.schema.sequences.len();
                    let case_insensitive = self.schema.case_insensitive;
                    self.schema
                        .sequences
                        .retain(|e| !crate::schema::same(&e.name, &name, case_insensitive));
                    self.schema.sequences.len() != before
                }
                _ => return false,
            };
            if !dropped && !if_exists {
                let what = format!("{kind:?}").to_ascii_lowercase();
                self.note(line, format!("drops {what} {name}, which doesn't exist"));
            }
        }
        true
    }
}

/// Renames the user-defined type `from` (perhaps schema-qualified) to `to` in `data_type`, an array's element included:
/// only its last identifier changes, so it stays in its schema.
fn retype(data_type: &mut DataType, from: &str, to: &str) {
    match data_type {
        DataType::Custom(name, _) if object(name) == from => {
            if let Some(ObjectNamePart::Identifier(last)) = name.0.last_mut() {
                last.value = to.to_owned();
            }
        }
        DataType::Array(element) => {
            use sqlparser::ast::ArrayElemTypeDef::*;
            if let AngleBracket(inner) | SquareBracket(inner, _) | Parenthesis(inner) | ParenthesisNotNull(inner) | Qualified(inner, _) =
                element
            {
                retype(inner, from, to);
            }
        }
        _ => {}
    }
}

/// The namespace (schema) an enum type's name puts it in, from its identifiers: none for an unqualified name, or one in
/// PostgreSQL's `public` or SQL Server's `dbo`, which type names leave out ([`crate::values::unqualified`]).
fn enum_namespace(name: &ObjectName) -> Option<String> {
    let parts: Vec<String> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.value.clone(),
            other => other.to_string(),
        })
        .collect();
    let (_, schema) = parts.split_last()?;
    match schema {
        [] => None,
        [only] if only == "public" || only == "dbo" => None,
        [only] => Some(only.clone()),
        _ => Some(schema.iter().map(|part| crate::names::quoted(part)).collect::<Vec<_>>().join(".")),
    }
}
