//! The schema a `db/structure.sql` declares, read with sqlparser.
//!
//! With `config.active_record.schema_format = :sql`, Rails dumps the schema
//! with the database's own tool (pg_dump, mysqldump or sqlite3's `.schema`).
//! Each statement is tokenized and parsed on its own, so one the parser or
//! this reader doesn't know is listed rather than fatal. Tables, columns,
//! keys, indexes, checks, foreign keys, enums, extensions, comments and views
//! become what the equivalent `db/schema.rb` declarations would; the dump's
//! session settings and the sequences behind serial columns are left out, as
//! Rails' Ruby schema dumper leaves them out.

mod text;
mod types;

use crate::read::{Column, Constraint, ForeignKey, Named, Schema, Table};
use anyhow::{Result, anyhow};
use serde_json::{Map, Value, json};
use sqlparser::ast::{
    AlterColumnOperation, AlterTable, AlterTableOperation, ColumnDef, ColumnOption, CommentObject, ConstraintCharacteristics, CreateIndex,
    CreateTable, CreateView, DeferrableInitial, Expr, ForeignKeyConstraint, GeneratedAs, GeneratedExpressionMode, Ident, IndexColumn,
    IndexType, Insert, NullsDistinctOption, ObjectName, ObjectNamePart, OrderBySort, ReferentialAction, SetExpr, Statement,
    TableConstraint, TableObject, UserDefinedTypeRepresentation, Value as Literal,
};
use sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::BTreeMap;
use text::{Source, Tokens};
use types::{Default, Engine};

/// Rails' own tables, which its Ruby schema dumper leaves out, and SQLite's.
fn internal(table: &str) -> bool {
    matches!(table, "schema_migrations" | "ar_internal_metadata") || table.starts_with("sqlite_")
}

/// What a dump writes around the schema: session settings, the sequences
/// behind serial columns, locks and the `DROP` before each `CREATE`.
fn boilerplate(words: &[String]) -> bool {
    let word = |at: usize| words.get(at).map(String::as_str);
    matches!(
        word(0),
        Some("SET" | "SELECT" | "LOCK" | "UNLOCK" | "USE" | "BEGIN" | "COMMIT" | "PRAGMA")
    ) || matches!(
        (word(0), word(1)),
        (Some("CREATE" | "ALTER"), Some("SEQUENCE")) | (Some("DROP"), Some("TABLE" | "VIEW"))
    ) || matches!(
        (word(0), word(1), word(2)),
        (Some("COMMENT"), Some("ON"), Some("EXTENSION" | "SCHEMA"))
    )
}

/// A statement's kind, as its limitation names it: `CREATE FUNCTION`, `ALTER TABLE`.
fn kind(words: &[String]) -> String {
    const MODIFIERS: [&str; 12] = [
        "OR",
        "REPLACE",
        "UNIQUE",
        "MATERIALIZED",
        "TEMPORARY",
        "TEMP",
        "UNLOGGED",
        "ONLY",
        "IF",
        "NOT",
        "EXISTS",
        "ON",
    ];
    let mut kept = words.iter().filter(|word| !MODIFIERS.contains(&word.as_str()));
    match (kept.next(), kept.next()) {
        (Some(verb), Some(object)) if matches!(verb.as_str(), "CREATE" | "ALTER" | "DROP" | "COMMENT" | "GRANT") => {
            format!("{verb} {object}")
        }
        (Some(verb), _) => verb.clone(),
        _ => "statement".into(),
    }
}

/// A table, type or index name, without PostgreSQL's default `public` schema.
fn object(name: &ObjectName) -> String {
    let parts: Vec<String> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.value.clone(),
            other => other.to_string(),
        })
        .collect();
    types::unqualified(&parts.join(".")).to_owned()
}

fn line_of(ident: &Ident, fallback: usize) -> usize {
    usize::try_from(ident.span.start.line)
        .ok()
        .filter(|line| *line > 0)
        .unwrap_or(fallback)
}

fn action(action: Option<&ReferentialAction>) -> Option<&'static str> {
    match action? {
        ReferentialAction::Cascade => Some("cascade"),
        ReferentialAction::SetNull => Some("nullify"),
        ReferentialAction::Restrict => Some("restrict"),
        ReferentialAction::NoAction | ReferentialAction::SetDefault => None,
    }
}

fn deferrable(characteristics: Option<&ConstraintCharacteristics>, data: &mut Map<String, Value>) {
    if let Some(characteristics) = characteristics.filter(|c| c.deferrable == Some(true)) {
        let initially = match characteristics.initially {
            Some(DeferrableInitial::Deferred) => "deferred",
            _ => "immediate",
        };
        data.insert("deferrable".into(), json!(initially));
    }
}

/// Rails' `concise_options`: one value for every column is that value alone.
fn concise(values: Map<String, Value>, columns: &[String]) -> Value {
    let first = values.values().next().cloned();
    match first {
        Some(first) if values.len() == columns.len() && values.values().all(|v| *v == first) => first,
        _ => Value::Object(values),
    }
}

/// Whether an item of a `CREATE TABLE`'s list starts a table constraint rather than a column.
fn constraint_item(tokens: &Tokens, at: usize, engine: Engine) -> bool {
    let Some(Token::Word(word)) = tokens.tokens.get(at).map(|t| &t.token) else {
        return false;
    };
    if word.quote_style.is_some() {
        return false;
    }
    match word.keyword {
        Keyword::CONSTRAINT | Keyword::PRIMARY | Keyword::UNIQUE | Keyword::FOREIGN | Keyword::CHECK => true,
        Keyword::EXCLUDE => matches!(tokens.tokens.get(at + 1).map(|t| &t.token), Some(Token::LParen | Token::Word(_))),
        // mysqldump quotes every name, so an unquoted KEY is an index; PostgreSQL may name a column `key`.
        Keyword::KEY | Keyword::INDEX | Keyword::FULLTEXT | Keyword::SPATIAL => engine == Engine::Mysql,
        _ => false,
    }
}

struct Reader {
    engine: Engine,
    schema: Schema,
    /// Columns a sequence, identity or auto-increment fills: table and column.
    sequences: Vec<(String, String)>,
    /// The kinds of the statements not read.
    unread: Vec<String>,
}

/// Reads the schema in the SQL `source`, from the file `path`.
pub fn read(source: &str, path: &str) -> Result<Schema> {
    let engine = Engine::of(source);
    let dialect: Box<dyn Dialect> = match engine {
        Engine::Postgres => Box::new(PostgreSqlDialect {}),
        Engine::Mysql => Box::new(MySqlDialect {}),
        Engine::Sqlite => Box::new(SQLiteDialect {}),
    };
    let tokens = Tokenizer::new(&*dialect, source)
        .tokenize_with_location()
        .map_err(|error| anyhow!("{path}:{}: {}", error.location.line, error.message))?;
    let text = Source::new(source);
    let mut reader = Reader {
        engine,
        schema: Schema {
            dialect: Some(engine.name()),
            ..Schema::default()
        },
        sequences: vec![],
        unread: vec![],
    };
    let mut statement = Vec::new();
    for token in tokens {
        match token.token {
            Token::SemiColon => {
                if !statement.is_empty() {
                    reader.statement(&*dialect, &Tokens::new(&text, std::mem::take(&mut statement)));
                }
            }
            Token::Whitespace(_) => {}
            _ => statement.push(token),
        }
    }
    if !statement.is_empty() {
        reader.statement(&*dialect, &Tokens::new(&text, statement));
    }
    Ok(reader.finish())
}

impl Reader {
    fn skip(&mut self, tokens: &Tokens) {
        self.schema.skip(tokens.line(), tokens.first_line());
        self.unread.push(kind(&tokens.words()));
    }

    fn statement(&mut self, dialect: &dyn Dialect, tokens: &Tokens) {
        if boilerplate(&tokens.words()) {
            return;
        }
        let mut parser = Parser::new(dialect).with_tokens_with_locations(tokens.tokens.clone());
        let Ok(statement) = parser.parse_statement() else {
            return self.skip(tokens);
        };
        let mut rest = Vec::new();
        loop {
            match parser.next_token().token {
                Token::EOF => break,
                Token::Word(word) => rest.push(word.value.to_ascii_uppercase()),
                other => rest.push(other.to_string()),
            }
        }
        // pg_dump ends a materialized view `WITH NO DATA`, which the parser leaves.
        let materialized = matches!(&statement, Statement::CreateView(view) if view.materialized);
        let complete = rest.is_empty() || materialized && (rest == ["WITH", "NO", "DATA"] || rest == ["WITH", "DATA"]);
        let read = complete
            && match &statement {
                Statement::CreateTable(create) => self.create_table(create, tokens),
                Statement::CreateIndex(index) => self.create_index(index, tokens),
                Statement::AlterTable(alter) => self.alter_table(alter, tokens),
                Statement::CreateType {
                    name,
                    representation: Some(UserDefinedTypeRepresentation::Enum { labels }),
                } => {
                    let values: Vec<&str> = labels.iter().map(|label| label.value.as_str()).collect();
                    self.schema.enums.push(Named {
                        name: object(name),
                        line: tokens.line(),
                        data: Map::from_iter([("values".to_owned(), json!(values))]),
                    });
                    true
                }
                Statement::CreateExtension(extension) => {
                    self.schema.extensions.push(Named {
                        name: extension.name.value.clone(),
                        line: tokens.line(),
                        data: Map::new(),
                    });
                    true
                }
                Statement::Comment {
                    object_type,
                    object_name,
                    comment,
                    ..
                } => self.comment(object_type, object_name, comment.as_deref()),
                Statement::CreateView(view) => self.create_view(view, tokens),
                Statement::Insert(insert) => self.insert(insert),
                _ => false,
            };
        if !read {
            self.skip(tokens);
        }
    }

    fn create_table(&mut self, create: &CreateTable, tokens: &Tokens) -> bool {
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

    fn column(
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

    /// A column-list's columns, or its expression, with each column's order, operator class and length.
    fn index_columns(&self, columns: &[IndexColumn], tokens: &Tokens, open: Option<usize>) -> (Vec<String>, Map<String, Value>) {
        let mut names = Vec::new();
        let (mut orders, mut opclasses, mut lengths) = (Map::new(), Map::new(), Map::new());
        for column in columns {
            let name = match &column.column.expr {
                Expr::Identifier(ident) => ident.value.clone(),
                // MySQL's prefix index: `name(20)`.
                Expr::Function(function) if self.engine == Engine::Mysql => {
                    let arguments = function.args.to_string();
                    let length = arguments.trim_matches(['(', ')']);
                    match length.parse::<i64>() {
                        Ok(length) => {
                            let name = object(&function.name);
                            lengths.insert(name.clone(), json!(length));
                            name
                        }
                        Err(_) => return self.index_expression(columns, tokens, open),
                    }
                }
                _ => return self.index_expression(columns, tokens, open),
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
                data.insert(key.into(), concise(values, &names));
            }
        }
        (names, data)
    }

    /// An expression index: the text inside its column list, as Rails reads it.
    fn index_expression(&self, columns: &[IndexColumn], tokens: &Tokens, open: Option<usize>) -> (Vec<String>, Map<String, Value>) {
        let expression = open
            .and_then(|open| tokens.inside(open, false))
            .unwrap_or_else(|| columns.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
        (vec![], Map::from_iter([("expression".to_owned(), json!(expression))]))
    }

    fn create_index(&mut self, index: &CreateIndex, tokens: &Tokens) -> bool {
        let table = object(&index.table_name);
        if internal(&table) {
            return true;
        }
        let Some(name) = index.name.as_ref().map(object) else {
            return false;
        };
        let on = tokens.find_keyword(0, tokens.len(), Keyword::ON).unwrap_or(0);
        let open = tokens.open(on, tokens.len());
        let (columns, mut data) = self.index_columns(&index.columns, tokens, open);
        match &index.using {
            None | Some(IndexType::BTree) => {}
            Some(using) => {
                data.insert("using".into(), json!(using.to_string().to_ascii_lowercase()));
            }
        }
        if index.predicate.is_some() {
            let after = open.and_then(|open| tokens.closing(open)).unwrap_or(0);
            if let Some(at) = tokens.find_keyword(after, tokens.len(), Keyword::WHERE) {
                data.insert("where".into(), json!(tokens.text(at + 1, tokens.len() - 1)));
            }
        }
        if !index.include.is_empty() {
            let include: Vec<&str> = index.include.iter().map(|ident| ident.value.as_str()).collect();
            data.insert("include".into(), json!(include));
        }
        if index.nulls_distinct == Some(false) {
            data.insert("nullsNotDistinct".into(), json!(true));
        }
        let line = tokens.line();
        let Some(table) = self.schema.table_mut(&table) else {
            return false;
        };
        table.constraints.push(Constraint {
            kind: if index.unique { "unique" } else { "index" },
            name: Some(name),
            columns,
            line,
            data,
        });
        true
    }

    fn foreign_key(&mut self, table: &str, key: &ForeignKeyConstraint, columns: Vec<String>, line: usize, not_valid: bool) {
        let mut data = Map::new();
        // Rails names keys `fk_rails_<hash>` itself and leaves that name out of schema.rb.
        if let Some(name) = key.name.as_ref().filter(|name| !name.value.starts_with("fk_rails_")) {
            data.insert("name".into(), json!(name.value));
        }
        if let Some(action) = action(key.on_delete.as_ref()) {
            data.insert("onDelete".into(), json!(action));
        }
        if let Some(action) = action(key.on_update.as_ref()) {
            data.insert("onUpdate".into(), json!(action));
        }
        if not_valid {
            data.insert("validate".into(), json!(false));
        }
        deferrable(key.characteristics.as_ref(), &mut data);
        let references: Vec<String> = key.referred_columns.iter().map(|c| c.value.clone()).collect();
        self.schema.foreign_keys.push(ForeignKey {
            from: table.to_owned(),
            to: object(&key.foreign_table),
            columns,
            references: if references.is_empty() { vec!["id".into()] } else { references },
            line,
            data,
        });
    }

    /// A table constraint of `CREATE TABLE` or `ALTER TABLE ... ADD`, whose
    /// text is `item` of `tokens`; whether it was read.
    fn constraint(
        &mut self,
        table: &str,
        constraint: &TableConstraint,
        tokens: &Tokens,
        item: Option<(usize, usize)>,
        not_valid: bool,
        line: usize,
    ) -> bool {
        let names = |columns: &[IndexColumn]| -> Option<Vec<String>> {
            columns
                .iter()
                .map(|column| match &column.column.expr {
                    Expr::Identifier(ident) => Some(ident.value.clone()),
                    _ => None,
                })
                .collect()
        };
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
        let mut data = Map::new();
        let (kind, name, columns) = match constraint {
            TableConstraint::PrimaryKey(key) => {
                let Some(columns) = names(&key.columns) else { return false };
                let Some(table) = self.schema.table_mut(table) else { return false };
                for column in table.columns.iter_mut().filter(|c| columns.contains(&c.name)) {
                    column.primary_key = true;
                    column.nullable = false;
                }
                table.constraints.retain(|c| c.kind != "primary-key");
                // schema.rb names no primary key, so neither does this.
                table.constraints.insert(
                    0,
                    Constraint {
                        kind: "primary-key",
                        name: None,
                        columns,
                        line,
                        data,
                    },
                );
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
                let (columns, options) = self.index_columns(&unique.columns, tokens, open(Keyword::UNIQUE));
                data = options;
                deferrable(unique.characteristics.as_ref(), &mut data);
                if matches!(unique.nulls_distinct, NullsDistinctOption::NotDistinct) {
                    data.insert("nullsNotDistinct".into(), json!(true));
                }
                ("unique", unique.name.as_ref().or(unique.index_name.as_ref()), columns)
            }
            TableConstraint::Index(index) => {
                let (columns, options) = self.index_columns(&index.columns, tokens, item.and_then(|(s, e)| tokens.open(s, e)));
                data = options;
                if let Some(using) = index.index_type.as_ref().filter(|t| !matches!(t, IndexType::BTree)) {
                    data.insert("using".into(), json!(using.to_string().to_ascii_lowercase()));
                }
                ("index", index.name.as_ref(), columns)
            }
            TableConstraint::FulltextOrSpatial(index) => {
                let (columns, options) = self.index_columns(&index.columns, tokens, item.and_then(|(s, e)| tokens.open(s, e)));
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
                    data.insert("validate".into(), json!(false));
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
            line,
            data,
        });
        true
    }

    fn alter_table(&mut self, alter: &AlterTable, tokens: &Tokens) -> bool {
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

    fn alter_column(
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

    fn comment(&mut self, object_type: &CommentObject, name: &ObjectName, comment: Option<&str>) -> bool {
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

    fn create_view(&mut self, view: &CreateView, tokens: &Tokens) -> bool {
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
    fn insert(&mut self, insert: &Insert) -> bool {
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
        self.schema.version = versions.max_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        true
    }

    fn finish(mut self) -> Schema {
        // A PostgreSQL sequence makes `integer` Rails' `serial`, and a column other than the key `bigserial`.
        if self.engine == Engine::Postgres {
            for (table, name) in &self.sequences {
                let column = self
                    .schema
                    .table_mut(table)
                    .and_then(|t| t.columns.iter_mut().find(|c| &c.name == name));
                if let Some(column) = column {
                    match (column.rails_type.as_str(), column.primary_key) {
                        ("integer", _) => column.rails_type = "serial".into(),
                        ("bigint", false) => column.rails_type = "bigserial".into(),
                        _ => {}
                    }
                }
            }
        }
        // A key declared on its column: SQLite's and MySQL's `id ... PRIMARY KEY`.
        for table in &mut self.schema.tables {
            let keys: Vec<String> = table.columns.iter().filter(|c| c.primary_key).map(|c| c.name.clone()).collect();
            if !keys.is_empty() && !table.constraints.iter().any(|c| c.kind == "primary-key") {
                table.constraints.insert(
                    0,
                    Constraint {
                        kind: "primary-key",
                        name: None,
                        columns: keys,
                        line: table.line,
                        data: Map::new(),
                    },
                );
            }
        }
        if !self.unread.is_empty() {
            let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
            for kind in &self.unread {
                *kinds.entry(kind).or_default() += 1;
            }
            let kinds: Vec<String> = kinds.iter().map(|(kind, count)| format!("{count} {kind}")).collect();
            let count = self.unread.len();
            let statements = if count == 1 { "statement isn't" } else { "statements aren't" };
            self.schema.limitations.push(format!(
                "{count} {statements} read ({}); metadata.skipped lists each.",
                kinds.join(", ")
            ));
        }
        self.schema
    }
}
