//! `CREATE TABLE` and `ALTER TABLE` statements: tables, their columns and the changes made to them.

use super::text::Tokens;
use super::types::{self, Default};
use super::{Reader, constraint_item, internal, line_of, object};
use crate::read::{Column, Constraint, Table};
use serde_json::{Map, Value, json};
use sqlparser::ast::{
    AlterColumnOperation, AlterTable, AlterTableOperation, ColumnDef, ColumnOption, CommentDef, CreateTable, CreateTableOptions, Expr,
    GeneratedAs, GeneratedExpressionMode, Ident, SqlOption, Value as Literal,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

/// The options of `CREATE TABLE` that `schema.rb` keeps as `create_table` options: `temporary`, `unlogged`, and
/// MySQL's charset, collation and comment, with the rest as `options` unless that is only `ENGINE=InnoDB`, as Rails'
/// MySQL schema dumper writes them.
fn table_options(create: &CreateTable) -> Map<String, Value> {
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
    let rest = rest.join(" ");
    if !rest.is_empty() && rest != "ENGINE=InnoDB" {
        data.insert("options".into(), json!(rest));
    }
    data
}

impl Reader {
    pub(super) fn create_table(&mut self, create: &CreateTable, tokens: &Tokens) -> bool {
        let name = object(&create.name);
        if internal(&name) {
            return true;
        }
        if create.query.is_some() || create.like.is_some() || create.clone.is_some() {
            return false;
        }
        let line = tokens.line();
        // The list's items as written, to give back each expression's own text.
        let items = tokens
            .open(0, tokens.len())
            .and_then(|open| Some((open, tokens.closing(open)?)))
            .map(|(open, close)| tokens.items(open + 1, close))
            .unwrap_or_default();
        let (constraint_items, column_items): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|(start, _)| constraint_item(tokens, *start, self.engine));
        let aligned = column_items.len() == create.columns.len() && constraint_items.len() == create.constraints.len();
        let enums: Vec<String> = self.schema.enums.iter().map(|e| e.name.clone()).collect();
        let mut table = Table {
            name: name.clone(),
            line,
            data: table_options(create),
            ..Table::default()
        };
        let mut constraints = Vec::new();
        for (at, definition) in create.columns.iter().enumerate() {
            let item = column_items.get(at).copied().filter(|_| aligned);
            let column = self.column(&name, definition, tokens, item, &enums, &mut constraints);
            table.columns.push(column);
        }
        table.constraints = constraints;
        self.schema.tables.push(table);
        let mut read = true;
        for (at, constraint) in create.constraints.iter().enumerate() {
            let item = constraint_items.get(at).copied().filter(|_| aligned);
            let line = item.map_or(line, |(start, _)| {
                usize::try_from(tokens.tokens[start].span.start.line).unwrap_or(line)
            });
            read &= self.constraint(&name, constraint, tokens, item, false, line);
        }
        read
    }

    pub(super) fn column(
        &mut self,
        table: &str,
        definition: &ColumnDef,
        tokens: &Tokens,
        item: Option<(usize, usize)>,
        enums: &[String],
        constraints: &mut Vec<Constraint>,
    ) -> Column {
        let line = line_of(&definition.name, tokens.line());
        let (rails_type, options) = types::rails_type(&definition.data_type, self.engine, enums);
        let mut column = Column {
            name: definition.name.value.clone(),
            line,
            rails_type,
            nullable: true,
            primary_key: false,
            default: None,
            options,
        };
        let array = column.options.get("array") == Some(&json!(true));
        // The text after a keyword of the column's item, up to the next option.
        let after = |keyword: Keyword| {
            let (start, end) = item?;
            let at = tokens.find_keyword(start, end, keyword)?;
            Some((at, end))
        };
        for option in &definition.options {
            match &option.option {
                ColumnOption::Null => column.nullable = true,
                ColumnOption::NotNull => column.nullable = false,
                ColumnOption::Default(expr) => {
                    let text = after(Keyword::DEFAULT).map(|(at, end)| {
                        let stop = tokens
                            .find(at + 2, end, |token| {
                                matches!(token, Token::Word(word) if matches!(word.keyword,
                                    Keyword::NOT | Keyword::NULL | Keyword::CONSTRAINT | Keyword::CHECK | Keyword::PRIMARY
                                    | Keyword::UNIQUE | Keyword::REFERENCES | Keyword::GENERATED | Keyword::COLLATE
                                    | Keyword::COMMENT | Keyword::ON | Keyword::AUTO_INCREMENT | Keyword::AUTOINCREMENT
                                    | Keyword::CHARACTER | Keyword::INVISIBLE))
                            })
                            .unwrap_or(end);
                        tokens.text(at + 1, stop - 1)
                    });
                    match types::default(expr, text, &column.rails_type, array) {
                        Default::None => {}
                        Default::Sequence => self.sequences.push((table.to_owned(), column.name.clone())),
                        Default::Value(value) => column.default = Some(value),
                    }
                }
                ColumnOption::PrimaryKey(_) => {
                    column.primary_key = true;
                    column.nullable = false;
                }
                ColumnOption::Unique(_) => constraints.push(Constraint {
                    kind: "unique",
                    name: option.name.as_ref().map(|name| name.value.clone()),
                    columns: vec![column.name.clone()],
                    line,
                    data: Map::new(),
                }),
                ColumnOption::ForeignKey(key) => self.foreign_key(table, key, vec![column.name.clone()], line, false),
                ColumnOption::Check(check) => {
                    let nested = matches!(*check.expr, Expr::Nested(_));
                    let expression = after(Keyword::CHECK)
                        .and_then(|(at, end)| tokens.inside(tokens.open(at, end)?, nested))
                        .unwrap_or_else(|| check.expr.to_string());
                    constraints.push(Constraint {
                        kind: "check",
                        name: option.name.as_ref().or(check.name.as_ref()).map(|name| name.value.clone()),
                        columns: vec![],
                        line,
                        data: Map::from_iter([("expression".to_owned(), json!(expression))]),
                    });
                }
                ColumnOption::Comment(comment) => {
                    column.options.insert("comment".into(), json!(comment));
                }
                ColumnOption::Collation(name) => {
                    column
                        .options
                        .insert("collation".into(), json!(name.to_string().trim_matches('"')));
                }
                ColumnOption::DialectSpecific(words)
                    if words.iter().any(|token| {
                        matches!(token, Token::Word(word) if matches!(word.keyword, Keyword::AUTO_INCREMENT | Keyword::AUTOINCREMENT))
                    }) =>
                {
                    self.sequences.push((table.to_owned(), column.name.clone()));
                }
                ColumnOption::Generated {
                    generation_expr: Some(expr),
                    generation_expr_mode,
                    generated_as,
                    ..
                } => {
                    let expression = after(Keyword::GENERATED)
                        .and_then(|(at, end)| tokens.inside(tokens.open(at, end)?, false))
                        .unwrap_or_else(|| expr.to_string());
                    column.options.insert("as".into(), json!(expression));
                    if *generation_expr_mode == Some(GeneratedExpressionMode::Stored) || *generated_as == GeneratedAs::ExpStored {
                        column.options.insert("stored".into(), json!(true));
                    }
                    column.options.insert("virtual".into(), json!(true));
                }
                ColumnOption::Generated { generation_expr: None, .. } | ColumnOption::Identity(_) => {
                    self.sequences.push((table.to_owned(), column.name.clone()));
                }
                _ => {}
            }
        }
        column
    }

    pub(super) fn alter_table(&mut self, alter: &AlterTable, tokens: &Tokens) -> bool {
        let table = object(&alter.name);
        if internal(&table) {
            return true;
        }
        if self.schema.table_mut(&table).is_none() {
            return false;
        }
        let (line, items) = (tokens.line(), tokens.items(0, tokens.len()));
        let aligned = items.len() == alter.operations.len();
        let mut read = true;
        for (at, operation) in alter.operations.iter().enumerate() {
            let item = items.get(at).copied().filter(|_| aligned);
            read &= match operation {
                AlterTableOperation::AddConstraint { constraint, not_valid } => {
                    self.constraint(&table, constraint, tokens, item, *not_valid, line)
                }
                AlterTableOperation::AlterColumn { column_name, op } => self.alter_column(&table, column_name, op, tokens, item),
                _ => false,
            };
        }
        read
    }

    pub(super) fn alter_column(
        &mut self,
        table: &str,
        name: &Ident,
        op: &AlterColumnOperation,
        tokens: &Tokens,
        item: Option<(usize, usize)>,
    ) -> bool {
        let sequence = (table.to_owned(), name.value.clone());
        let Some(column) = self
            .schema
            .table_mut(table)
            .and_then(|t| t.columns.iter_mut().find(|c| c.name == name.value))
        else {
            return false;
        };
        match op {
            AlterColumnOperation::SetDefault { value } => {
                let text = item.and_then(|(start, end)| {
                    let at = tokens.find_keyword(start, end, Keyword::DEFAULT)?;
                    Some(tokens.text(at + 1, end - 1))
                });
                let array = column.options.get("array") == Some(&json!(true));
                match types::default(value, text, &column.rails_type, array) {
                    Default::None => column.default = None,
                    Default::Sequence => self.sequences.push(sequence),
                    Default::Value(value) => column.default = Some(value),
                }
                true
            }
            AlterColumnOperation::AddGenerated { .. } => {
                self.sequences.push(sequence);
                true
            }
            _ => false,
        }
    }
}
