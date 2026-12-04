//! `COMMENT ON`, `CREATE VIEW` and `INSERT` statements: comments, views and the migration versions Rails records.

use super::text::Tokens;
use super::{Reader, internal, object};
use crate::read::Table;
use serde_json::{Map, Value, json};
use sqlparser::ast::{CommentObject, CreateView, Expr, Insert, ObjectName, SetExpr, TableObject, Value as Literal};
use sqlparser::keywords::Keyword;

impl Reader {
    pub(super) fn comment(&mut self, object_type: &CommentObject, name: &ObjectName, comment: Option<&str>) -> bool {
        let comment = comment.map_or(Value::Null, |c| json!(c));
        let name = object(name);
        match object_type {
            CommentObject::Table | CommentObject::View | CommentObject::MaterializedView => {
                if internal(&name) {
                    return true;
                }
                let Some(table) = self.schema.table_mut(&name) else { return false };
                table.data.insert("comment".into(), comment);
                true
            }
            CommentObject::Column => {
                let Some((table, column)) = name.rsplit_once('.') else {
                    return false;
                };
                if internal(table) {
                    return true;
                }
                let column = self
                    .schema
                    .table_mut(table)
                    .and_then(|t| t.columns.iter_mut().find(|c| c.name == column));
                let Some(column) = column else { return false };
                column.options.insert("comment".into(), comment);
                true
            }
            CommentObject::Index => {
                let index = self
                    .schema
                    .tables
                    .iter_mut()
                    .flat_map(|t| t.constraints.iter_mut())
                    .find(|c| c.name.as_deref() == Some(name.as_str()));
                let Some(index) = index else { return false };
                index.data.insert("comment".into(), comment);
                true
            }
            _ => false,
        }
    }

    pub(super) fn create_view(&mut self, view: &CreateView, tokens: &Tokens) -> bool {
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
        self.schema.tables.push(Table {
            name: object(&view.name),
            line: tokens.line(),
            view: true,
            data,
            ..Table::default()
        });
        true
    }

    /// Rails' own rows: the migration versions in `schema_migrations`, whose latest is the schema's version.
    pub(super) fn insert(&mut self, insert: &Insert) -> bool {
        let TableObject::TableName(name) = &insert.table else {
            return false;
        };
        match object(name).as_str() {
            "schema_migrations" => {}
            "ar_internal_metadata" => return true,
            _ => return false,
        }
        let Some(SetExpr::Values(values)) = insert.source.as_ref().map(|query| query.body.as_ref()) else {
            return false;
        };
        let versions = values.rows.iter().filter_map(|row| match row.first() {
            Some(Expr::Value(value)) => match &value.value {
                Literal::SingleQuotedString(version) | Literal::Number(version, _) => Some(version.to_string()),
                _ => None,
            },
            _ => None,
        });
        // Versions are timestamps: the longest, then the greatest, is the latest.
        // Across every insert, so the latest doesn't depend on the order of the statements.
        let earlier = self.schema.version.take();
        self.schema.version = versions.chain(earlier).max_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        true
    }
}
