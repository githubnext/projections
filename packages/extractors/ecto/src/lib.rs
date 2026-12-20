//! The core of the `ecto-schema` built-in, public so a team composes its own schema conventions on top of it rather
//! than fork it: the tables, columns, keys and associations an Elixir application's Ecto schema modules declare, with
//! the indexes and check constraints its migrations leave, read without Elixir, Mix or a database, as `database/v0`.
//!
//! `schema` and `embedded_schema` are read as Ecto's macros define them, with `@primary_key`, `@foreign_key_type`,
//! `@timestamps_opts` and `@schema_prefix` (set in the module, or by a used module's `__using__`). Migrations under
//! `priv/<repo>/migrations` are applied in order for their indexes, unique indexes and check constraints.
//!
//! The built-in is [`defaults`], a composition of named stages over a [`Database`]: [`STAGE_FILES`] reads the sources
//! that may declare or configure schemas, [`STAGE_SCHEMAS`] reads their schema modules with the schema [`Dsl`],
//! [`STAGE_MIGRATIONS`] applies the migrations and [`STAGE_ENTITIES`] draws the tables. A team's field macros are macros
//! of its own in that DSL ([`Dsl::define`], built from [`Reader::expand`] and the others' readings), defined by a stage
//! before [`STAGE_SCHEMAS`]; [`main`] runs a composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_ecto::{Macro, STAGE_SCHEMAS, Stage, defaults};
//!
//! fn main() -> std::process::ExitCode {
//!     // `soft_delete()` is the team's macro for the column every soft-deleted table has.
//!     let macros = Stage::new("macros", |database| {
//!         database.dsl.define(
//!             "soft_delete",
//!             Macro::new(|reader, schema, call, within| {
//!                 if reader.expand(schema, call.statement, "field :deleted_at, :utc_datetime", within).is_err() {
//!                     schema.unread.push((call.statement.line, call.statement.compact()));
//!                 }
//!             }),
//!         );
//!         Ok(())
//!     });
//!     projections_extractor_ecto::main(defaults().before(STAGE_SCHEMAS, [macros]))
//! }
//! ```

mod build;
mod migrations;
mod pipeline;
mod read;

pub use build::extraction;
pub use migrations::{Index, Migrations, default_index_name};
pub use pipeline::{Databases, Pipeline, STAGE_ENTITIES, STAGE_FILES, STAGE_MIGRATIONS, STAGE_SCHEMAS, Stage, defaults};
pub use projections_extractor_elixir_support::{Arg, Block, Call, Expr, Kind, parse};
pub use read::{
    Aliases, Association, AssociationKind, Column, Defaults, Dsl, Invocation, Macro, PrimaryKey, Reader, Schema, Within, schemas,
    schemas_with, underscore, using_defaults,
};

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, database_extraction, strings};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::process::ExitCode;

/// The built-in's name, which [`main`] reports its failures under.
pub const EXTRACTOR: &str = "ecto-schema";

/// What the reader always leaves out, listed in `metadata.limitations`.
pub const LIMITATIONS: [&str; 6] = [
    "The data model the schema modules declare, not a live database: columns come from fields, belongs_to, embeds and timestamps, so nullability, database defaults and columns no schema declares aren't known.",
    "Column types are Ecto types as written (:string, {:array, :string}, Ecto.Enum), not the database's types.",
    "belongs_to is drawn as a foreign key whether or not a migration enforces it; has_one and has_many add one on the related schema's column when that schema has no belongs_to for it.",
    "Indexes, unique indexes and check constraints come from the migrations' change and up functions, applied in order; those created with execute, conditionally or in loops, and those on tables no schema maps, are left out.",
    "@primary_key, @foreign_key_type, @timestamps_opts, @schema_prefix and aliases are read where the module sets them, or where a used module's __using__ (or a module it uses) sets them literally.",
    "Embedded schemas are drawn as cards of their own; the columns that embed them name their module in their type.",
];

/// Directories whose sources describe other applications: tests, fixtures, dependencies and build output.
const IGNORED: [&str; 10] = [
    "test",
    "tests",
    "fixtures",
    "examples",
    "vendor",
    "node_modules",
    "tmp",
    "deps",
    "_build",
    "priv",
];

/// The sources discovered without `inputs.paths`.
const DISCOVERED: &str = "**/lib/**/*.ex";

fn ignored(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|segment| IGNORED.contains(&segment))
}

/// Whether `path` is an Elixir source in a `lib` directory.
fn in_lib(path: &str) -> bool {
    path.ends_with(".ex") && path.split('/').rev().skip(1).any(|segment| segment == "lib")
}

/// Whether `path` is a migration: `[<app>/]priv/<repo>/migrations/<name>.exs`.
fn migration(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(parts.as_slice(), [.., "priv", _, "migrations", name] if name.ends_with(".exs"))
}

fn under(path: &str, directory: &str) -> bool {
    let directory = directory.trim_start_matches("./").trim_end_matches('/');
    directory.is_empty() || directory == "." || path == directory || path.starts_with(&format!("{directory}/"))
}

/// A line starting a schema: `schema "table"`, `schema(` (its table possibly on the next line) or `embedded_schema`.
fn schema_start() -> &'static regex::Regex {
    static PATTERN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| regex::Regex::new(r#"(?m)^[ \t]*(?:schema\s*(?:\(\s*)?"|embedded_schema\b)"#).expect("valid pattern"))
}

/// Whether source text may declare a schema.
fn declares_schema(text: &str) -> bool {
    schema_start().is_match(text)
}

/// Whether source text defines a `__using__` macro, which may configure the schemas that use it or alias their
/// associations' modules.
fn configures_schemas(text: &str) -> bool {
    text.contains("defmacro __using__")
}

/// The migration directories to read, from `inputs.migrations`: `None` to discover them, an empty list for none.
fn migration_inputs(definition: &Value) -> Result<Option<Vec<String>>> {
    Ok(match definition["inputs"].get("migrations") {
        None | Some(Value::Bool(true)) => None,
        Some(Value::Bool(false)) => Some(vec![]),
        Some(Value::String(directory)) => Some(vec![directory.clone()]),
        Some(value) => Some(strings(value, "inputs.migrations")?),
    })
}

/// A source that may declare or configure schemas, parsed: its path, its statements and whether its schema modules
/// are read (it is selected and declares one) rather than only the `__using__` macros it defines.
pub struct Source {
    pub path: String,
    pub statements: Vec<Expr>,
    pub schemas: bool,
}

/// A statement not read, by its file and line (0 for a whole file), and why.
pub type Skipped = (String, usize, String);

/// What stages share: the revision they read, the schema DSL, the sources, the schemas they declare, the migrations
/// applied, and the entities, relationships and metadata they draw.
pub struct Database<'c> {
    /// The extractor's context: the revision's files and the definition's inputs.
    pub cx: &'c Context,
    /// The schema DSL schema blocks are read with: Ecto's own, [`Dsl::ecto`], until a stage changes it.
    pub dsl: Dsl,
    /// The sources that may declare or configure schemas, by [`STAGE_FILES`].
    pub sources: Vec<Source>,
    /// The schemas they declare, by [`STAGE_SCHEMAS`].
    pub schemas: Vec<Schema>,
    /// The migrations applied, in order, and their files, by [`STAGE_MIGRATIONS`].
    pub migrations: Migrations,
    pub migration_files: Vec<String>,
    /// What wasn't read: whole files (line 0, a diagnostic each) and migration statements (in `metadata.skipped`).
    pub skipped: Vec<Skipped>,
    /// The extraction's entities and relationships, by [`STAGE_ENTITIES`].
    pub entities: Vec<Value>,
    pub relationships: Vec<Value>,
    /// More metadata of the extraction, beside its framework, sources, migrations, skipped statements and limitations.
    pub metadata: Map<String, Value>,
}

impl<'c> Database<'c> {
    /// What stages start from for the revision `cx` examines.
    pub fn new(cx: &'c Context) -> Self {
        Database {
            cx,
            dsl: Dsl::ecto(),
            sources: vec![],
            schemas: vec![],
            migrations: Migrations::default(),
            migration_files: vec![],
            skipped: vec![],
            entities: vec![],
            relationships: vec![],
            metadata: Map::new(),
        }
    }

    /// The files stage: the sources `inputs.paths` selects (every `lib` directory's by default) that declare a schema,
    /// and those anywhere in `lib` that define a `__using__` macro, parsed. A revision without schema modules has no
    /// schema.
    pub fn read_files(&mut self) -> Result<()> {
        let (cx, files, definition) = (self.cx, self.cx.files()?, self.cx.definition());
        let selected = match definition["inputs"].get("paths") {
            None => None,
            Some(Value::String(path)) => Some(vec![path.clone()]),
            Some(value) => Some(strings(value, "inputs.paths")?),
        };
        ensure!(
            selected.as_ref().is_none_or(|paths| !paths.is_empty()),
            "inputs.paths must name at least one directory or file"
        );
        let chosen = |f: &str| match &selected {
            Some(paths) => f.ends_with(".ex") && paths.iter().any(|p| under(f, p)),
            None => in_lib(f) && !ignored(f),
        };
        // Schemas come from the selected files; the `__using__` macros that configure them may be anywhere in `lib`.
        let candidates: Vec<&String> = files.iter().filter(|f| chosen(f) || (in_lib(f) && !ignored(f))).collect();
        for path in candidates {
            let text = cx.read_source(path)?;
            let (schema, configuring) = (chosen(path) && declares_schema(&text), configures_schemas(&text));
            if !schema && !configuring {
                continue;
            }
            match parse(&text, path) {
                Ok(statements) => self.sources.push(Source {
                    path: path.clone(),
                    statements,
                    schemas: schema,
                }),
                Err(error) => self.skipped.push((path.clone(), 0, format!("{error:#}"))),
            }
        }
        // A revision without schema modules (before the application had any) has no schema.
        match &selected {
            None => {
                cx.subject_matches(DISCOVERED, &self.schema_files())?;
            }
            Some(paths) => {
                for path in paths {
                    cx.subject_exists(path)?;
                }
            }
        }
        Ok(())
    }

    /// The sources whose schema modules are read.
    fn schema_files(&self) -> Vec<String> {
        self.sources
            .iter()
            .filter(|source| source.schemas)
            .map(|source| source.path.clone())
            .collect()
    }

    /// The schemas stage: the schema modules the sources declare, their blocks read with the DSL, configured by the
    /// `__using__` macros any source defines.
    pub fn read_schemas(&mut self) -> Result<()> {
        let mut using = BTreeMap::new();
        for source in &self.sources {
            using_defaults(&source.statements, None, &mut using);
        }
        for source in self.sources.iter().filter(|source| source.schemas) {
            self.schemas
                .extend(schemas_with(&source.statements, &source.path, &using, &self.dsl));
        }
        Ok(())
    }

    /// The migrations stage: the migrations `inputs.migrations` names (every `priv/<repo>/migrations` by default),
    /// applied in their timestamps' order.
    pub fn apply_migrations(&mut self) -> Result<()> {
        let (cx, files) = (self.cx, self.cx.files()?);
        let directories = migration_inputs(cx.definition())?;
        let mut migration_files: Vec<&String> = files
            .iter()
            .filter(|f| match &directories {
                None => migration(f) && !ignored_outside_priv(f),
                Some(directories) => f.ends_with(".exs") && directories.iter().any(|d| under(f, d)),
            })
            .collect();
        // Migrations run in their timestamps' order, which their names start with.
        migration_files.sort_by(|a, b| a.rsplit('/').next().cmp(&b.rsplit('/').next()).then(a.cmp(b)));
        for path in &migration_files {
            let text = cx.read_source(path)?;
            match parse(&text, path) {
                Ok(statements) => self.migrations.apply(path, &statements),
                Err(error) => self.skipped.push(((*path).clone(), 0, format!("{error:#}"))),
            }
        }
        self.migration_files = migration_files.into_iter().cloned().collect();
        Ok(())
    }

    /// The entities stage: each table, its columns, keys and indexes, and the foreign keys between them.
    pub fn draw(&mut self) -> Result<()> {
        let (entities, relationships, unmatched) = build::extraction(&self.schemas, &self.migrations);
        self.entities.extend(entities);
        self.relationships.extend(relationships);
        self.skipped.extend(self.migrations.skipped.iter().cloned());
        self.skipped.extend(unmatched);
        Ok(())
    }

    /// The extraction, with a diagnostic for each file not read and the counts of statements not read.
    fn extraction(self) -> Result<Value> {
        let cx = self.cx;
        for (path, line, reason) in &self.skipped {
            if *line == 0 {
                cx.diagnose(&format!("{path}: not read: {reason}"));
            }
        }
        let quiet = self.skipped.iter().filter(|(_, line, _)| *line > 0).count();
        if quiet > 0 {
            cx.diagnose(&format!(
                "{quiet} migration statements weren't read; they are listed in metadata.skipped"
            ));
        }
        let unread: usize = self.schemas.iter().map(|schema| schema.unread.len()).sum();
        if unread > 0 {
            cx.diagnose(&format!(
                "{unread} statements in schema blocks aren't Ecto's; each table lists them in data.unread"
            ));
        }
        let mut metadata = self.metadata.clone();
        metadata.insert("framework".into(), json!("ecto"));
        metadata.insert(
            "authority".into(),
            json!("Ecto schema modules and migrations, read statically by Projections"),
        );
        metadata.insert("sources".into(), json!(self.schema_files()));
        metadata.insert("migrations".into(), json!(self.migration_files.len()));
        metadata.insert(
            "skipped".into(),
            json!(
                self.skipped
                    .iter()
                    .map(|(source, line, reason)| json!({"source": source, "line": line, "reason": reason}))
                    .collect::<Vec<_>>()
            ),
        );
        metadata.insert("limitations".into(), json!(LIMITATIONS));
        database_extraction(json!({
            "protocolVersion": 0,
            "schema": "database/v0",
            "entities": self.entities,
            "relationships": self.relationships,
            "metadata": metadata,
        }))
    }
}

/// The extraction `pipeline` make of the revision `cx` examines: the built-in's, for [`defaults`].
pub fn extract(cx: &Context, pipeline: Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut database = Database::new(cx);
    for stage in &pipeline.0 {
        stage.run(&mut database)?;
    }
    database.extraction()
}

/// Runs `pipeline` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]).
pub fn main(pipeline: Pipeline) -> ExitCode {
    projections_extractor_sdk::main_with(projections_extractor_sdk::Summaries::Messages, EXTRACTOR, |cx| {
        extract(cx, pipeline)
    })
}

/// Whether a migration is under a directory that holds other applications' files (a dependency's, a test's).
fn ignored_outside_priv(path: &str) -> bool {
    path.split('/')
        .rev()
        .skip(1)
        .any(|segment| segment != "priv" && IGNORED.contains(&segment))
}

#[cfg(test)]
mod tests {
    use super::{declares_schema, ignored, in_lib, migration};

    #[test]
    fn finds_sources_and_migrations() {
        assert!(in_lib("lib/shop/accounts/customer.ex"));
        assert!(in_lib("apps/shop/lib/shop/customer.ex"));
        assert!(!in_lib("test/support/fixtures.ex"));
        assert!(ignored("deps/ecto/lib/ecto/schema.ex"));
        assert!(migration("priv/repo/migrations/20240101000000_create_customers.exs"));
        assert!(migration("apps/shop/priv/analytics_repo/migrations/20240101_add.exs"));
        assert!(!migration("priv/repo/seeds.exs"));
        assert!(declares_schema("  schema \"customers\" do\n"));
        assert!(!declares_schema("  # the schema \"x\" in docs\n"));
        assert!(declares_schema("  schema(\n    \"customers\"\n  ) do\n"));
        assert!(declares_schema("  schema  \"customers\" do\n"));
    }
}
