//! Go ORM schema: the tables, columns, keys and indexes the models a Go application registers with xorm or GORM
//! declare in their struct tags, read from its source with no Go toolchain, no build and no database.
//!
//! Models are found where the code registers them (xorm's `RegisterModel`, `Sync` and `Sync2`, GORM's
//! `AutoMigrate`; only `RegisterModel` of xorm's when the code keeps that list), resolved through each file's imports. Tables
//! are named by a `TableName()` method returning a literal, else by the ORM's naming (xorm's configured mapper, GORM's
//! pluralized snake case). Foreign keys are the ones GORM associations declare, and `<table>_id` columns linked to the
//! table they name, marked inferred.

mod build;
mod lex;
mod model;
mod naming;
mod read;
mod tags;

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, Descriptor, Trust, database_extraction, strings};
use serde_json::{Value, json};

pub const ID: &str = "go-orm-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Go ORM schema",
        description: "Tables, columns, keys and indexes of the xorm and GORM models a Go application registers, read from their struct tags",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "paths": "Directories or files of Go source to read models from; otherwise every .go file but tests, vendor and testdata",
            "exclude": "Directories or files of Go source not to read, such as migrations that sync snapshots of tables the models already declare",
            "inferForeignKeys": "Set false to draw only the foreign keys GORM associations declare, without those inferred from <table>_id column names; default true",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/*.go"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    named_or(inputs, &["paths"], under(".", &["**/*.go"]))
}

const LIMITATIONS: [&str; 5] = [
    "The data model the registered structs declare, not a live database: columns come from exported fields and their xorm or gorm tags, and a database type is known only where a tag names it.",
    "Models are those passed to RegisterModel, Sync, Sync2 or AutoMigrate as new(T), &T{} or T{}, with only RegisterModel's for xorm when some file calls it (a direct Sync or Sync2 is then a schema change, such as a migration's); models registered from a slice, a variable or another module aren't found, and are listed in metadata.unresolved when the call names them.",
    "Tables are named by a TableName() method that returns a string literal, else by the ORM's naming: xorm's mapper as SetMapper configures it (SnakeMapper by default), GORM's pluralized snake case (singular with SingularTable). Table prefixes and custom naming strategies aren't applied.",
    "xorm declares no foreign keys, so a <table>_id column is linked to the table it names (or GORM's plural of it), marked inferred (data.inferred, confidence derived); one named otherwise (owner_id for a user) isn't linked. GORM associations' foreign keys are declared.",
    "Embedded structs (xorm extends, GORM's embedded fields and gorm.Model) are read as the table's own columns, and one from another module is listed in metadata.unresolved; any other struct field (an xorm embedded struct without extends, such as a JSON column, or a GORM field tagged with a type or serializer) is one column.",
];

/// Directories whose Go files aren't the application's: dependencies and test data.
const IGNORED: [&str; 3] = ["vendor", "testdata", "node_modules"];

/// The suffix of a Go test file.
const TEST_SUFFIX: &str = "_test.go";

/// The sources discovered without `inputs.paths`.
const DISCOVERED: &str = "**/*.go";

/// A Go module's file, whose `module` directive gives the import path of the packages under its directory.
const GO_MOD: &str = "go.mod";

/// The module path a `go.mod` declares (`module example.com/forge`, quoted or not).
fn module_path(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("module")?;
        let path = rest.split("//").next()?.trim().trim_matches(|c| c == '"' || c == '`');
        (!path.is_empty() && rest.starts_with(char::is_whitespace)).then(|| path.to_owned())
    })
}

/// Whether `path` is a Go source of the application: not a test, nor under a dependency or test data directory.
fn application_source(path: &str) -> bool {
    path.ends_with(".go") && !path.ends_with(TEST_SUFFIX) && !path.split('/').any(|segment| IGNORED.contains(&segment))
}

fn under(path: &str, directory: &str) -> bool {
    let directory = directory.trim_start_matches("./").trim_end_matches('/');
    directory.is_empty() || directory == "." || path == directory || path.starts_with(&format!("{directory}/"))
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
    let excluded = match definition["inputs"].get("exclude") {
        None => Vec::new(),
        Some(Value::String(path)) => vec![path.clone()],
        Some(value) => strings(value, "inputs.exclude")?,
    };
    let infer = match definition["inputs"].get("inferForeignKeys") {
        None => true,
        Some(Value::Bool(infer)) => *infer,
        Some(_) => anyhow::bail!("inputs.inferForeignKeys must be true or false"),
    };
    let chosen = |file: &str| {
        application_source(file)
            && selected.as_ref().is_none_or(|paths| paths.iter().any(|path| under(file, path)))
            && !excluded.iter().any(|path| under(file, path))
    };
    let mut sources = Vec::new();
    for path in files.iter().filter(|file| chosen(file)) {
        sources.push(read::read(path, &cx.read_source(path)?));
    }
    let declares = read::declares(&sources);
    let registering: Vec<String> = sources
        .iter()
        .filter(|file| !file.unnamed_registries.is_empty() || file.registrations.iter().any(&declares))
        .map(|file| file.path.clone())
        .collect();
    // A revision that registers no models (before the application had any) has no schema.
    match &selected {
        None => {
            cx.subject_matches(DISCOVERED, &registering)?;
        }
        Some(paths) => {
            for path in paths {
                cx.subject_exists(path)?;
            }
        }
    }
    let mut modules = Vec::new();
    for path in files.iter().filter(|file| *file == GO_MOD || file.ends_with(&format!("/{GO_MOD}"))) {
        if let Some(module) = module_path(&cx.read_source(path)?) {
            let directory = path.strip_suffix(GO_MOD).unwrap_or_default().trim_end_matches('/').to_owned();
            modules.push(model::Module { directory, path: module });
        }
    }
    let found = model::models(&sources, &modules);
    let (entities, relationships) = build::extraction(&found.models, infer);
    if !found.unresolved.is_empty() {
        cx.diagnose(&format!(
            "{} model references weren't resolved; they are listed in metadata.unresolved",
            found.unresolved.len()
        ));
    }
    let mut orms: Vec<&str> = found.models.iter().map(|model| model.orm.name()).collect();
    orms.sort_unstable();
    orms.dedup();
    database_extraction(json!({
        "protocolVersion": 0,
        "schema": "database/v0",
        "entities": entities,
        "relationships": relationships,
        "metadata": {
            "framework": orms.join(", "),
            "authority": "Go struct tags of the registered xorm and GORM models, read statically by Projections",
            "sources": registering,
            "unresolved": found.unresolved.iter().map(|(source, line, reason)| json!({"source": source, "line": line, "reason": reason})).collect::<Vec<_>>(),
            "limitations": LIMITATIONS,
        },
    }))
}

/// Whether Go `source` registers a model with xorm or GORM, as this extractor reads registrations: explore proposes it
/// only where some file does.
pub fn registers_models(source: &str) -> bool {
    let file = read::read("", source);
    !file.registrations.is_empty() || !file.unnamed_registries.is_empty()
}

#[cfg(test)]
mod tests {
    use super::application_source;

    #[test]
    fn application_sources_leave_out_tests_and_dependencies() {
        assert!(application_source("models/actions/runner_group.go"));
        assert!(!application_source("models/actions/runner_group_test.go"));
        assert!(!application_source("vendor/xorm.io/xorm/engine.go"));
        assert!(!application_source("models/testdata/fixture.go"));
        assert!(!application_source("README.md"));
    }
}
