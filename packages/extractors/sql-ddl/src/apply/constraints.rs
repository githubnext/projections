//! Indexes, foreign keys and the other table constraints, wherever a statement declares them, and their drops and
//! renames.

use super::Applier;
use super::tables::primary;
use crate::dialect::Dialect;
use crate::schema::{Constraint, ForeignKey};
use crate::values::{action, deferrable, object};
use serde_json::{Map, Value, json};
use sqlparser::ast::{Expr, ForeignKeyConstraint, IndexColumn, IndexType, NullsDistinctOption, OrderBySort, TableConstraint};
use sqlparser::keywords::Keyword;

/// The columns of a column list, by name, when it names only columns.
fn names(columns: &[IndexColumn]) -> Option<Vec<String>> {
    columns
        .iter()
        .map(|column| match &column.column.expr {
            Expr::Identifier(ident) => Some(ident.value.clone()),
            _ => None,
        })
        .collect()
}

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    /// A column list's columns, or its expression, with each column's `order`, `opclass` and `length`, by column.
    pub(super) fn index_columns(&self, columns: &[IndexColumn], open: Option<usize>) -> (Vec<String>, Map<String, Value>) {
        let mut names = Vec::new();
        let (mut orders, mut opclasses, mut lengths) = (Map::new(), Map::new(), Map::new());
        for column in columns {
            let name = match &column.column.expr {
                Expr::Identifier(ident) => ident.value.clone(),
                // MySQL's prefix index: `name(20)`.
                Expr::Function(function) if self.dialect == Dialect::Mysql => {
                    let arguments = function.args.to_string();
                    let length = arguments.trim_matches(['(', ')']);
                    match length.parse::<i64>() {
                        Ok(length) => {
                            let name = object(&function.name);
                            lengths.insert(name.clone(), json!(length));
                            name
                        }
                        Err(_) => return self.index_expression(columns, open),
                    }
                }
                _ => return self.index_expression(columns, open),
            };
            let options = &column.column.options;
            let nulls = options.nulls_first.map(|first| if first { "NULLS FIRST" } else { "NULLS LAST" });
            match (&options.sort, nulls) {
                (Some(OrderBySort::Desc), None) => {
                    orders.insert(name.clone(), json!("desc"));
                }
                (sort, Some(nulls)) => {
                    let desc = matches!(sort, Some(OrderBySort::Desc)).then_some("DESC ").unwrap_or_default();
                    orders.insert(name.clone(), json!(format!("{desc}{nulls}")));
                }
                _ => {}
            }
            if let Some(opclass) = &column.operator_class {
                opclasses.insert(name.clone(), json!(object(opclass)));
            }
            names.push(name);
        }
        let mut data = Map::new();
        for (key, values) in [("order", orders), ("opclass", opclasses), ("length", lengths)] {
            if !values.is_empty() {
                data.insert(key.into(), Value::Object(values));
            }
        }
        (names, data)
    }

    /// An expression index: the text inside its column list, as written.
    fn index_expression(&self, columns: &[IndexColumn], open: Option<usize>) -> (Vec<String>, Map<String, Value>) {
        let expression = open
            .and_then(|open| self.tokens().inside(open, false))
            .unwrap_or_else(|| columns.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
        (vec![], Map::from_iter([("expression".to_owned(), json!(expression))]))
    }

    pub(super) fn foreign_key(&mut self, table: &str, key: &ForeignKeyConstraint, columns: Vec<String>, line: usize, not_valid: bool) {
        let mut data = Map::new();
        if not_valid {
            data.insert("notValid".into(), json!(true));
        }
        deferrable(key.characteristics.as_ref(), &mut data);
        let origin = self.origin(line);
        self.schema.foreign_keys.push(ForeignKey {
            name: key.name.as_ref().map(|name| name.value.clone()),
            from: table.to_owned(),
            to: object(&key.foreign_table),
            columns,
            // Without columns, the referenced table's primary key, which `Schema::finish` fills in.
            references: key.referred_columns.iter().map(|c| c.value.clone()).collect(),
            on_delete: key.on_delete.as_ref().map(action),
            on_update: key.on_update.as_ref().map(action),
            origin,
            data,
        });
    }

    /// A table constraint of `CREATE TABLE` or `ALTER TABLE ... ADD`, whose text is `item` of the statement's tokens;
    /// whether it was read.
    pub(super) fn constraint(
        &mut self,
        table: &str,
        constraint: &TableConstraint,
        item: Option<(usize, usize)>,
        not_valid: bool,
        line: usize,
    ) -> bool {
        let tokens = self.tokens();
        // The text inside the parentheses after a keyword of the item.
        let inside = |keyword: Keyword, unwrap: bool| {
            let (start, end) = item?;
            let at = tokens.find_keyword(start, end, keyword)?;
            tokens.inside(tokens.open(at, end)?, unwrap)
        };
        let open = |keyword: Keyword| {
            let (start, end) = item?;
            tokens.open(tokens.find_keyword(start, end, keyword)?, end)
        };
        let origin = self.origin(line);
        let mut data = Map::new();
        let (kind, name, columns) = match constraint {
            TableConstraint::PrimaryKey(key) => {
                let Some(columns) = names(&key.columns) else { return false };
                let sqlite = self.dialect == crate::dialect::Dialect::Sqlite;
                let Some(table) = self.schema.table_mut(table) else { return false };
                let case_insensitive = table.case_insensitive;
                let keyed = |name: &str| columns.iter().any(|c| crate::schema::same(c, name, case_insensitive));
                for column in table.columns.iter_mut().filter(|c| keyed(&c.name)) {
                    column.primary_key = true;
                    // SQLite's key columns may hold NULL (see `tables::sqlite_keys`).
                    if !sqlite {
                        column.nullable = false;
                    }
                }
                table.constraints.retain(|c| c.kind != "primary-key");
                let mut key_constraint = primary(columns, origin);
                key_constraint.name = key.name.as_ref().map(|name| name.value.clone());
                table.constraints.insert(0, key_constraint);
                return true;
            }
            TableConstraint::ForeignKey(key) => {
                if self.schema.table_mut(table).is_none() {
                    return false;
                }
                let columns = key.columns.iter().map(|c| c.value.clone()).collect();
                self.foreign_key(table, key, columns, line, not_valid);
                return true;
            }
            TableConstraint::Unique(unique) => {
                let (columns, options) = self.index_columns(&unique.columns, open(Keyword::UNIQUE));
                data = options;
                deferrable(unique.characteristics.as_ref(), &mut data);
                if matches!(unique.nulls_distinct, NullsDistinctOption::NotDistinct) {
                    data.insert("nullsNotDistinct".into(), json!(true));
                }
                ("unique", unique.name.as_ref().or(unique.index_name.as_ref()), columns)
            }
            TableConstraint::Index(index) => {
                let (columns, options) = self.index_columns(&index.columns, item.and_then(|(s, e)| tokens.open(s, e)));
                data = options;
                if let Some(using) = index.index_type.as_ref().filter(|t| !matches!(t, IndexType::BTree)) {
                    data.insert("using".into(), json!(using.to_string().to_ascii_lowercase()));
                }
                ("index", index.name.as_ref(), columns)
            }
            TableConstraint::FulltextOrSpatial(index) => {
                let (columns, options) = self.index_columns(&index.columns, item.and_then(|(s, e)| tokens.open(s, e)));
                data = options;
                let kind = if index.fulltext { "fulltext" } else { "spatial" };
                data.insert("indexType".into(), json!(kind));
                ("index", index.opt_index_name.as_ref(), columns)
            }
            TableConstraint::Check(check) => {
                let nested = matches!(*check.expr, Expr::Nested(_));
                let expression = inside(Keyword::CHECK, nested).unwrap_or_else(|| check.expr.to_string());
                data.insert("expression".into(), json!(expression));
                if not_valid {
                    data.insert("notValid".into(), json!(true));
                }
                ("check", check.name.as_ref(), vec![])
            }
            TableConstraint::Exclude(exclude) => {
                let expression = inside(Keyword::EXCLUDE, false)
                    .unwrap_or_else(|| exclude.elements.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
                data.insert("expression".into(), json!(expression));
                if let Some(using) = &exclude.index_method {
                    data.insert("using".into(), json!(using.value.to_ascii_lowercase()));
                }
                if let Some(predicate) = exclude.where_clause.as_ref().and_then(|_| inside(Keyword::WHERE, false)) {
                    data.insert("where".into(), json!(predicate));
                }
                deferrable(exclude.characteristics.as_ref(), &mut data);
                ("exclusion", exclude.name.as_ref(), vec![])
            }
            _ => return false,
        };
        let name = name.map(|name| name.value.clone());
        let Some(table) = self.schema.table_mut(table) else { return false };
        table.constraints.push(Constraint {
            kind,
            name,
            columns,
            origin,
            data,
        });
        true
    }
}
