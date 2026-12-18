//! The schema a `db/structure.sql` declares, read with the `sql-ddl` library.
//!
//! With `config.active_record.schema_format = :sql`, Rails dumps the schema with the database's own tool (pg_dump,
//! mysqldump or sqlite3's `.schema`). `sql-ddl` parses each statement on its own and applies the ones Rails' Ruby schema
//! dumper would read, so one the parser or the dumper doesn't know is listed rather than fatal. Tables, columns, keys,
//! indexes, checks, foreign keys, enums, extensions, comments and views become what the equivalent `db/schema.rb`
//! declarations would, with their SQL types and defaults as the Rails types and values schema.rb writes; the dump's
//! session settings and the sequences behind serial columns are left out, as the dumper leaves them out.

mod types;

use crate::read::{Column, Constraint, ForeignKey, Named, Schema, Table};
use anyhow::Result;
use projections_extractor_sql_ddl::sqlparser::ast::{
    self as sql, AlterColumnOperation, AlterTableOperation, CommentObject, Expr, Insert, SetExpr, TableObject,
    UserDefinedTypeRepresentation, Value as Literal,
};
use projections_extractor_sql_ddl::values::object;
use projections_extractor_sql_ddl::{self as ddl, Dialect, Rules, Script, apply};
use serde_json::{Map, Value, json};
use types::Default;

/// Rails' own tables, which its Ruby schema dumper leaves out, and SQLite's.
fn internal(table: &str) -> bool {
    matches!(table, "schema_migrations" | "ar_internal_metadata") || table.starts_with("sqlite_")
}

/// What a dump writes around the schema: session settings, the sequences behind serial columns, locks and the `DROP`
/// before each `CREATE`.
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

/// The statements Rails' schema dumper reads from a dump: a named index, not PostgreSQL's unnamed one.
fn dumped(statement: &sql::Statement) -> bool {
    match statement {
        sql::Statement::CreateTable(_)
        | sql::Statement::AlterTable(_)
        | sql::Statement::CreateExtension(_)
        | sql::Statement::CreateView(_) => true,
        sql::Statement::CreateIndex(index) => index.name.is_some(),
        sql::Statement::CreateType { representation, .. } => matches!(representation, Some(UserDefinedTypeRepresentation::Enum { .. })),
        sql::Statement::Comment { object_type, .. } => matches!(
            object_type,
            CommentObject::Table | CommentObject::View | CommentObject::MaterializedView | CommentObject::Column | CommentObject::Index
        ),
        _ => false,
    }
}

/// The `ALTER TABLE` operations a dump writes that the dumper reads: constraints, and the defaults and identities of
/// columns.
fn dumped_operation(operation: &AlterTableOperation) -> bool {
    matches!(
        operation,
        AlterTableOperation::AddConstraint { .. }
            | AlterTableOperation::AlterColumn {
                op: AlterColumnOperation::SetDefault { .. } | AlterColumnOperation::AddGenerated { .. },
                ..
            }
    )
}

/// Rails' own rows: the migration versions in `schema_migrations`, whose latest is the schema's version.
fn insert(insert: &Insert, version: &mut Option<String>) -> bool {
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
    let earlier = version.take();
    *version = versions.chain(earlier).max_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    true
}

/// Rails' `concise_options`: one value for every column is that value alone.
fn concise(values: Map<String, Value>, columns: &[String]) -> Value {
    let first = values.values().next().cloned();
    match first {
        Some(first) if values.len() == columns.len() && values.values().all(|v| *v == first) => first,
        _ => Value::Object(values),
    }
}

/// A referential action as schema.rb names it; `NO ACTION` and `SET DEFAULT` are its default, left out.
fn rails_action(action: Option<&str>) -> Option<&'static str> {
    match action? {
        "cascade" => Some("cascade"),
        "set null" => Some("nullify"),
        "restrict" => Some("restrict"),
        _ => None,
    }
}

/// A constraint's data as schema.rb writes it: `validate: false` for `NOT VALID`, and each by-column option concise.
fn rails_data(mut data: Map<String, Value>, columns: &[String]) -> Map<String, Value> {
    if data.remove("notValid").is_some() {
        data.insert("validate".into(), json!(false));
    }
    for key in ["order", "opclass", "length"] {
        if let Some(Value::Object(values)) = data.remove(key) {
            data.insert(key.into(), concise(values, columns));
        }
    }
    data
}

struct Converter {
    dialect: Dialect,
    enums: Vec<String>,
}

impl Converter {
    fn column(&self, column: ddl::Column) -> Column {
        let (mut rails_type, mut options) = types::rails_type(&column.data_type, self.dialect, &self.enums);
        options.extend(column.options);
        if let Some(generated) = column.generated {
            options.insert("as".into(), json!(generated.expression));
            if generated.stored {
                options.insert("stored".into(), json!(true));
            }
            options.insert("virtual".into(), json!(true));
        }
        // A PostgreSQL sequence makes `integer` Rails' `serial`, and a column other than the key `bigserial`.
        if self.dialect == Dialect::Postgres && column.identity.is_some() {
            match (rails_type.as_str(), column.primary_key) {
                ("integer", _) => rails_type = "serial".into(),
                ("bigint", false) => rails_type = "bigserial".into(),
                _ => {}
            }
        }
        let array = options.get("array") == Some(&json!(true));
        let default = column.default.and_then(
            |default| match types::default(&default.expr, Some(default.text), &rails_type, array) {
                Default::Value(value) => Some(value),
                Default::None | Default::Sequence => None,
            },
        );
        Column {
            name: column.name,
            line: column.origin.line,
            rails_type,
            nullable: column.nullable,
            primary_key: column.primary_key,
            default,
            options,
        }
    }

    fn table(&self, table: ddl::Table) -> Table {
        let mut data = table.data;
        // schema.rb has no SQLite table options.
        data.remove("withoutRowid");
        data.remove("strict");
        let settings = table.settings.join(" ");
        if !settings.is_empty() && settings != "ENGINE=InnoDB" {
            data.insert("options".into(), json!(settings));
        }
        let constraints = table
            .constraints
            .into_iter()
            .map(|constraint| Constraint {
                kind: constraint.kind,
                // schema.rb names no primary key, so neither does this.
                name: constraint.name.filter(|_| constraint.kind != "primary-key"),
                line: constraint.origin.line,
                data: rails_data(constraint.data, &constraint.columns),
                columns: constraint.columns,
            })
            .collect();
        Table {
            name: table.name,
            line: table.origin.line,
            view: table.view,
            columns: table.columns.into_iter().map(|column| self.column(column)).collect(),
            constraints,
            data,
        }
    }
}

fn foreign_key(key: ddl::ForeignKey) -> ForeignKey {
    let mut data = Map::new();
    // Rails names keys `fk_rails_<hash>` itself and leaves that name out of schema.rb.
    if let Some(name) = key.name.filter(|name| !name.starts_with("fk_rails_")) {
        data.insert("name".into(), json!(name));
    }
    for (option, action) in [("onDelete", key.on_delete), ("onUpdate", key.on_update)] {
        if let Some(action) = rails_action(action) {
            data.insert(option.into(), json!(action));
        }
    }
    data.extend(rails_data(key.data, &key.columns));
    ForeignKey {
        from: key.from,
        to: key.to,
        columns: key.columns,
        // A reference without columns to a table the dump doesn't create is to `id`.
        references: if key.references.is_empty() {
            vec!["id".into()]
        } else {
            key.references
        },
        line: key.origin.line,
        data,
    }
}

fn named(item: ddl::Named) -> Named {
    Named {
        name: item.name,
        line: item.origin.line,
        data: item.data,
    }
}

/// Reads the schema in the SQL `source`, from the file `path`.
pub fn read(source: &str, path: &str) -> Result<Schema> {
    let dialect = Dialect::of_dump(source);
    // As the dump writes its names, which Rails' schema dumper keeps.
    let script = Script::parse_dump(source, path, dialect)?;
    let rules = Rules {
        excluded: Box::new(internal),
        statements: Box::new(dumped),
        operations: Box::new(dumped_operation),
    };
    let mut state = ddl::Schema::default();
    let mut version = None;
    for statement in script.statements() {
        if boilerplate(&statement.words()) {
            continue;
        }
        let read = match &statement.ast {
            Some(sql::Statement::Insert(row)) => insert(row, &mut version),
            _ => apply(&mut state, &statement, path, dialect, &rules),
        };
        if !read {
            // Every statement not read, each by its whole first line, as Rails lists them.
            let skipped = ddl::Skipped {
                origin: ddl::Origin::new(path, statement.line()),
                text: statement.tokens.first_line().to_owned(),
                kind: statement.kind(),
            };
            state.record(skipped, usize::MAX);
        }
    }
    state.finish();
    let converter = Converter {
        dialect,
        enums: state.enums.iter().map(|e| e.name.clone()).collect(),
    };
    Ok(Schema {
        format: None,
        version,
        limitations: state.unread().into_iter().collect(),
        skipped: state.skipped.into_iter().map(|s| (s.origin.line, s.text)).collect(),
        tables: state.tables.into_iter().map(|table| converter.table(table)).collect(),
        foreign_keys: state.foreign_keys.into_iter().map(foreign_key).collect(),
        enums: state.enums.into_iter().map(named).collect(),
        extensions: state.extensions.into_iter().map(named).collect(),
        dialect: Some(dialect.name()),
    })
}
