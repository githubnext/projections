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

mod constraints;
mod objects;
mod tables;
mod text;
mod types;

use crate::read::{Constraint, Named, Schema};
use anyhow::{Result, anyhow};
use serde_json::{Map, Value, json};
use sqlparser::ast::{
    ConstraintCharacteristics, DeferrableInitial, Ident, ObjectName, ObjectNamePart, ReferentialAction, Statement,
    UserDefinedTypeRepresentation,
};
use sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::BTreeMap;
use text::{Source, Tokens};
use types::Engine;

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
        // A reference without columns is to the referenced table's primary key, `id` when it has none.
        let tables = &self.schema.tables;
        for key in self.schema.foreign_keys.iter_mut().filter(|key| key.references.is_empty()) {
            key.references = tables
                .iter()
                .find(|table| table.name == key.to)
                .and_then(|table| table.constraints.iter().find(|c| c.kind == "primary-key"))
                .map_or_else(|| vec!["id".into()], |primary| primary.columns.clone());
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
