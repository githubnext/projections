//! Drizzle schema: a database's schema from drizzle-kit's migration snapshots, for PostgreSQL, MySQL and SQLite.
//!
//! The built-in is the TypeScript library `@githubnext/projections-drizzle`'s snapshot reader
//! (`packages/extractors/drizzle-typescript`), bundled with the parts of Drizzle Kit it reads histories with into one
//! program, which Projections ships and runs with the machine's Node.js
//! (`projections_extractor_typescript_support::node_program`). It reads files alone and needs no `--trust`. Interim,
//! until the library publishes to npm (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`): this
//! crate describes it, and holds what must run before or without Node: the extraction of a revision with nothing to
//! read, and which files are a config or a migration folder, which `projections explore` reads too.

use anyhow::Result;
use projections_extractor_sdk::{Context, Descriptor, Program, basename, extraction, parent};
use serde_json::{Value, json};
use std::path::Path;

pub const ID: &str = "drizzle-schema";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Drizzle schema",
        description: "Database schema from Drizzle ORM migration snapshots for PostgreSQL, MySQL and SQLite",
        schema: "database/v0",
        renderer: "database",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "out": "Migrations folder relative to the project root. Overrides `config`. By default, look for migrations and read the config's `out`",
            "config": "Config file relative to the project root. By default, look for `drizzle.config.*`",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/drizzle.config.*", "**/meta/_journal.json", "**/snapshot.json"],
        ..Descriptor::default()
    }
}

pub fn runs_tools(_inputs: &Value) -> bool {
    false
}

pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named(inputs, &["out"]);
    if hints.is_empty() {
        hints.extend(named(inputs, &["config"]));
        hints.extend(under(
            ".",
            &[
                "**/drizzle.config.*",
                "**/meta/_journal.json",
                "**/meta/*_snapshot.json",
                "**/migration.sql",
                "**/snapshot.json",
            ],
        ));
    }
    hints
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// Node.js its program runs on, which reads files alone.
pub fn programs(_inputs: &Value) -> Vec<Program> {
    vec![Program::fixed("node", INSTALL_NODE)]
}

/// The Node.js releases its program runs on: those Drizzle Kit runs on, as its `engines` says (`^20.19.0 || >=22.12.0`),
/// which the program checks too.
const REQUIRES_NODE: &str = "Node.js 20.19 or newer (22.12 or newer on Node.js 22)";

/// How to install the Node.js its program runs on: one Drizzle Kit runs on, as its `engines` says.
const INSTALL_NODE: &str =
    "install Node.js 20.19 or newer, or 22.12 or newer on Node.js 22 (https://nodejs.org/en/download), as the project's own build does";

/// The schema of the revision's latest migration, read by the library's program with the machine's Node.js.
pub fn collect(cx: &Context) -> Result<Value> {
    if let Some(extraction) = without_migrations(cx)? {
        return Ok(extraction);
    }
    // Interim: the library's program, until @githubnext/projections-drizzle publishes to npm.
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("drizzle-typescript")
        .join("dist")
        .join("helper")
        .join("drizzle-schema.mjs");
    let mut extraction = projections_extractor_typescript_support::node_program(
        cx,
        "helpers/node/drizzle-schema.mjs",
        source,
        "npm run build --workspace @githubnext/projections-drizzle",
        REQUIRES_NODE,
    )?;
    projections_extractor_sdk::numbers::read_written(&mut extraction);
    projections_extractor_sdk::exported(extraction, "database/v0")
}

/// The config files drizzle-kit reads, by name.
const CONFIGS: [&str; 7] = [
    "drizzle.config.ts",
    "drizzle.config.mts",
    "drizzle.config.cts",
    "drizzle.config.js",
    "drizzle.config.mjs",
    "drizzle.config.cjs",
    "drizzle.config.json",
];

/// drizzle-kit 0.x's journal, in its migrations folder.
const JOURNAL: &str = "meta/_journal.json";

/// drizzle-kit 1.0's snapshot, beside each migration's `migration.sql`.
const SNAPSHOT: &str = "snapshot.json";

/// What the library looks for when discovery finds no migrations, as globs.
const DISCOVERED: [&str; 2] = ["**/meta/_journal.json", "**/snapshot.json"];

/// Whether `file` is installed, never the project's own.
fn ignored(file: &str) -> bool {
    file.split('/').any(|segment| segment == "node_modules")
}

/// Whether `file` is a drizzle-kit config, as the library finds one: by its name, outside `node_modules`.
pub fn is_config(file: &str) -> bool {
    !ignored(file) && CONFIGS.contains(&basename(file))
}

/// The migrations folder `file` belongs to, as the library finds one: a 0.x journal's, or a 1.0 snapshot's beside its
/// `migration.sql` in `files` (the SDK's sorted listing), outside `node_modules`.
pub fn migration_root<'a>(file: &'a str, files: &[String]) -> Option<&'a str> {
    if ignored(file) {
        return None;
    }
    if file == JOURNAL || file.ends_with("/meta/_journal.json") {
        return Some(parent(parent(file)));
    }
    let (migration, name) = file.rsplit_once('/')?;
    if name != SNAPSHOT || basename(migration) == "meta" {
        return None;
    }
    files.binary_search(&format!("{migration}/migration.sql")).ok()?;
    Some(parent(migration))
}

/// What the library always leaves out, listed in `metadata.limitations`: its `snapshotLimitations`.
const LIMITATIONS: [&str; 5] = [
    "The schema of the latest migration drizzle-kit generated, read from its snapshot: not the TypeScript schema (a change not yet generated isn't seen), and not a live database.",
    "PostgreSQL, MySQL and SQLite (with Turso) snapshots are read; SingleStore, MSSQL, CockroachDB and Gel aren't. drizzle-kit 0.x snapshots must be of the versions 0.31 writes (`drizzle-kit up` upgrades older ones).",
    "Sequences, roles, row-level security policies, privileges and views' columns aren't drawn, and neither are views drizzle-kit doesn't manage (`.existing()`).",
    "A constraint name drizzle-kit made itself (`<table>_<columns>_fk`, `_fkey`, `_unique`, `_key`) isn't shown, and a primary key's never is, so the same schema reads the same from drizzle-kit 0.x and 1.0.",
    "An index's operator classes, storage parameters and nulls ordering aren't drawn; checks and partial indexes are their SQL, without their table's own qualifier.",
];

/// The extraction of a revision the library would find nothing to read in, with nothing it needs Node to read: absent,
/// as the library's is. That is one where `inputs.out`, or else `inputs.config`, names nothing the revision has, or, for
/// a definition that names neither, one with no config or migrations folder. `None` for any other revision or
/// definition: one the library refuses (an input it doesn't take, or a path that leaves the project), which it reports,
/// and one whose existence this can't tell (a path the declared scope lists files below but not itself).
fn without_migrations(cx: &Context) -> Result<Option<Value>> {
    let inputs = &cx.definition()["inputs"];
    if !accepted(inputs) {
        return Ok(None);
    }
    let named = ["out", "config"].into_iter().find_map(|key| inputs.get(key));
    match named {
        Some(Value::String(path)) => {
            // The project itself always exists, so the library reads it.
            let Some(path) = project_path(path).filter(|path| path != ".") else {
                return Ok(None);
            };
            if !matches!(cx.exists(&path), Ok(false)) {
                return Ok(None);
            }
            cx.subject_exists(&path)?;
            cx.missing_input(&path);
        }
        Some(_) => return Ok(None),
        None => {
            let files = cx.files()?;
            if files.iter().any(|file| is_config(file) || migration_root(file, files).is_some()) {
                return Ok(None);
            }
            cx.subject_matches_any(&DISCOVERED, &[])?;
        }
    }
    let metadata = json!({
        "framework": "drizzle",
        "authority": "drizzle-kit migration snapshots, read by Projections",
        "limitations": LIMITATIONS,
        "sources": [],
    });
    Ok(Some(extraction("database/v0", vec![], vec![], Some(metadata))))
}

/// Whether the library takes `inputs` as the built-in's options (its `SNAPSHOT_OPTIONS`): none, or only `out` and
/// `config`, each a string that names something.
fn accepted(inputs: &Value) -> bool {
    match inputs {
        Value::Null => true,
        Value::Object(inputs) => inputs
            .iter()
            .all(|(key, value)| matches!(key.as_str(), "out" | "config") && value.as_str().is_some_and(|path| !path.is_empty())),
        _ => false,
    }
}

/// `path` as a project-relative path, read lexically as the library's `projectPath` reads it (`./drizzle/` is
/// `drizzle`, and the project itself is `.`), or `None` for one the library refuses: absolute, with a backslash or a
/// drive, or leaving the project.
fn project_path(path: &str) -> Option<String> {
    if path.starts_with('/') || path.contains(['\\', ':']) {
        return None;
    }
    let mut segments: Vec<&str> = vec![];
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            segment => segments.push(segment),
        }
    }
    Some(if segments.is_empty() { ".".to_owned() } else { segments.join("/") })
}

#[cfg(test)]
mod tests;
