//! Ecto schema: the tables, columns, keys and associations an Elixir
//! application's Ecto schema modules declare, with the indexes and check
//! constraints its migrations leave, read without Elixir, Mix or a database.
//!
//! `schema` and `embedded_schema` are read as Ecto's macros define them,
//! with `@primary_key`, `@foreign_key_type`, `@timestamps_opts` and
//! `@schema_prefix` (set in the module, or by a used module's `__using__`).
//! Migrations under `priv/<repo>/migrations` are applied in order for their
//! indexes, unique indexes and check constraints.

mod build;
mod migrations;
mod read;

pub use migrations::{Index, Migrations, default_index_name};
pub use read::{Association, AssociationKind, Column, Defaults, PrimaryKey, Schema, schemas, underscore, using_defaults};

use anyhow::{Result, ensure};
use projections_extractor_elixir_support::parse;
use projections_extractor_sdk::{Context, Descriptor, Trust, database_extraction, strings};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const ID: &str = "ecto-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Ecto schema",
        description: "Ecto schema modules: tables, fields, keys, associations and embeds, with the indexes and check constraints migrations add",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "paths": "Directories or files to read schema modules from; otherwise every lib directory's .ex files",
            "migrations": "Migration directories, or false to read none; otherwise every priv/<repo>/migrations",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["lib/**/*.ex", "**/lib/**/*.ex"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named(inputs, &["paths"]);
    if hints.is_empty() {
        hints = under(".", &["**/lib/**/*.ex"]);
    }
    match &inputs["migrations"] {
        Value::Bool(false) => {}
        Value::Null | Value::Bool(true) => hints.extend(under(".", &["**/priv/*/migrations/**"])),
        _ => hints.extend(named(inputs, &["migrations"])),
    }
    hints
}

const LIMITATIONS: [&str; 6] = [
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

pub fn collect(cx: &Context) -> Result<Value> {
    let (files, definition) = (cx.files()?, cx.definition());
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
    let mut sources = vec![];
    let mut skipped: Vec<(String, usize, String)> = vec![];
    for path in candidates {
        let text = cx.read_source(path)?;
        let (schema, configuring) = (chosen(path) && declares_schema(&text), configures_schemas(&text));
        if !schema && !configuring {
            continue;
        }
        match parse(&text, path) {
            Ok(statements) => sources.push((path.clone(), statements, schema)),
            Err(error) => skipped.push((path.clone(), 0, format!("{error:#}"))),
        }
    }
    let schema_files: Vec<String> = sources.iter().filter(|(_, _, schema)| *schema).map(|(p, ..)| p.clone()).collect();
    // A revision without schema modules (before the application had any) has no schema.
    match &selected {
        None => {
            cx.subject_matches(DISCOVERED, &schema_files)?;
        }
        Some(paths) => {
            for path in paths {
                cx.subject_exists(path)?;
            }
        }
    }
    let mut using = BTreeMap::new();
    for (_, statements, _) in &sources {
        using_defaults(statements, None, &mut using);
    }
    let mut read = vec![];
    for (path, statements, schema) in &sources {
        if *schema {
            read.extend(schemas(statements, path, &using));
        }
    }
    let mut migrations = Migrations::default();
    let directories = migration_inputs(definition)?;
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
            Ok(statements) => migrations.apply(path, &statements),
            Err(error) => skipped.push(((*path).clone(), 0, format!("{error:#}"))),
        }
    }
    let (entities, relationships, unmatched) = build::extraction(&read, &migrations);
    skipped.extend(migrations.skipped.iter().cloned());
    skipped.extend(unmatched);
    for (path, line, reason) in &skipped {
        if *line == 0 {
            cx.diagnose(&format!("{path}: not read: {reason}"));
        }
    }
    let quiet = skipped.iter().filter(|(_, line, _)| *line > 0).count();
    if quiet > 0 {
        cx.diagnose(&format!(
            "{quiet} migration statements weren't read; they are listed in metadata.skipped"
        ));
    }
    let unread: usize = read.iter().map(|schema| schema.unread.len()).sum();
    if unread > 0 {
        cx.diagnose(&format!(
            "{unread} statements in schema blocks aren't Ecto's; each table lists them in data.unread"
        ));
    }
    database_extraction(json!({
        "protocolVersion": 0,
        "schema": "database/v0",
        "entities": entities,
        "relationships": relationships,
        "metadata": {
            "framework": "ecto",
            "authority": "Ecto schema modules and migrations, read statically by Projections",
            "sources": schema_files,
            "migrations": migration_files.len(),
            "skipped": skipped.iter().map(|(source, line, reason)| json!({"source": source, "line": line, "reason": reason})).collect::<Vec<_>>(),
            "limitations": LIMITATIONS,
        },
    }))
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
