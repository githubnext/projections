//! What sql-schema reads: migrations replayed in order, statements it can't read listed and bounded, and each layout
//! and dialect it knows.

use projections_extractor_sdk::{normalize_extraction, repository_files, testing};
use projections_extractor_sql_schema::collect;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

/// The extraction of `files` with `inputs`, and its diagnostics.
fn extract(files: &[(&str, &str)], inputs: Value) -> (Value, String) {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in files {
        write(root.path(), path, text);
    }
    let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": inputs});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, collect).unwrap();
    (extraction, cx.diagnostics())
}

fn entities(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

fn columns(extraction: &Value, table: &str) -> Vec<String> {
    let prefix = format!("column:table%3A{table}/");
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str().and_then(|id| id.strip_prefix(&prefix)).map(str::to_owned))
        .collect()
}

#[test]
fn migrations_replay_renames_and_drops_and_keys_follow_them() {
    let (extraction, diagnostics) = extract(
        &[
            (
                "migrations/001_init.up.sql",
                "CREATE TABLE teams (id serial PRIMARY KEY, name text);
CREATE TABLE people (id serial PRIMARY KEY, team_id int REFERENCES teams (id), nick text, legacy text);
CREATE INDEX people_nick_idx ON people (nick);
CREATE TABLE scratch (id int);",
            ),
            (
                "migrations/002_rework.up.sql",
                "ALTER TABLE teams RENAME TO squads;
ALTER TABLE squads RENAME COLUMN id TO squad_id;
ALTER TABLE people RENAME COLUMN team_id TO squad_id;
ALTER TABLE people DROP COLUMN legacy, ADD COLUMN email varchar(200) NOT NULL DEFAULT '';
ALTER TABLE people ALTER COLUMN nick SET NOT NULL, ALTER COLUMN email DROP DEFAULT;
ALTER INDEX people_nick_idx RENAME TO people_nickname_idx;
DROP TABLE scratch;
DROP TABLE IF EXISTS never_was;
DROP TABLE missing;",
            ),
        ],
        json!({}),
    );
    let tables = entities(&extraction);
    assert!(!tables.contains_key("table:teams") && !tables.contains_key("table:scratch"));
    assert_eq!(columns(&extraction, "people"), ["id", "squad_id", "nick", "email"]);
    let nick = &tables["column:table%3Apeople/nick"]["data"];
    assert_eq!(nick["nullable"], false);
    assert_eq!(tables["column:table%3Apeople/email"]["data"]["hasDefault"], false);
    assert!(tables.contains_key("constraint:table%3Apeople/index/people_nickname_idx"));
    let key = tables
        .values()
        .find(|e| e["data"]["type"] == "foreign-key")
        .expect("the key to squads");
    assert_eq!(
        (&key["data"]["columns"], &key["data"]["target"], &key["data"]["references"]),
        (&json!(["squad_id"]), &json!("table:squads"), &json!(["squad_id"]))
    );
    // Dropping a table that never was is a note, not a failure; `IF EXISTS` isn't even that.
    assert_eq!(
        extraction["metadata"]["notes"],
        json!(["migrations/002_rework.up.sql:9: drops table missing, which doesn't exist"])
    );
    assert!(diagnostics.contains("drops table missing"), "{diagnostics}");
}

#[test]
fn statements_it_cannot_read_are_listed_with_bounded_diagnostics() {
    let functions: String = (0..30)
        .map(|n| format!("CREATE FUNCTION f{n}() RETURNS int LANGUAGE sql AS $$ SELECT {n} $$;\n"))
        .collect();
    let (extraction, diagnostics) = extract(
        &[
            ("db/migrations/1_functions.sql", &functions),
            ("db/migrations/2_broken.sql", "CREATE TABLE broken (note text DEFAULT 'unclosed);\n"),
            (
                "db/migrations/3_after.sql",
                "CREATE TABLE after_broken (id int PRIMARY KEY);\nCREATE TABLE odd (id int) PARTITION BY RANGE (id) WHATEVER;\n",
            ),
        ],
        json!({"dialect": "postgresql"}),
    );
    // Every file after the one that can't be tokenized is still applied.
    assert!(entities(&extraction).contains_key("table:after_broken"));
    let metadata = &extraction["metadata"];
    assert_eq!(metadata["skippedCount"], 31);
    assert_eq!(metadata["skipped"][30]["kind"], "CREATE TABLE");
    assert!(
        metadata["notes"][0].as_str().unwrap().starts_with("db/migrations/2_broken.sql:1:"),
        "{}",
        metadata["notes"]
    );
    let lines: Vec<&str> = diagnostics.lines().collect();
    assert_eq!(
        lines.iter().filter(|line| line.contains("not a schema statement")).count(),
        20,
        "{diagnostics}"
    );
    assert!(
        lines.contains(&"11 more statements aren't read; metadata.skipped lists them"),
        "{diagnostics}"
    );
    assert!(metadata["limitations"].as_array().unwrap().contains(&json!(
        "31 statements aren't read (30 CREATE FUNCTION, 1 CREATE TABLE); metadata.skipped lists each."
    )));
}

#[test]
fn reads_liquibase_changelogs_and_atlas_directories() {
    let (liquibase, _) = extract(
        &[
            (
                "db/migrations/001-users.sql",
                "--liquibase formatted sql\n--changeset dev:1\nCREATE TABLE users (id int PRIMARY KEY);\n--rollback DROP TABLE users;\n",
            ),
            (
                "db/migrations/002-email.sql",
                "-- liquibase formatted sql\n--changeset dev:2\nALTER TABLE users ADD COLUMN email text;\n",
            ),
        ],
        json!({}),
    );
    assert_eq!(liquibase["metadata"]["layout"], "liquibase");
    assert_eq!(columns(&liquibase, "users"), ["id", "email"]);
    let (atlas, _) = extract(
        &[
            ("migrations/atlas.sum", "h1:abc=\n"),
            ("migrations/20240102000000_b.sql", "ALTER TABLE a ADD COLUMN b int;\n"),
            (
                "migrations/20240101000000_a.sql",
                "CREATE TABLE a (id int);\nCREATE TABLE atlas_schema_revisions (version text);\n",
            ),
        ],
        json!({}),
    );
    assert_eq!(atlas["metadata"]["layout"], "atlas");
    assert_eq!(columns(&atlas, "a"), ["id", "b"]);
    // Atlas's own revisions table is bookkeeping.
    assert!(!entities(&atlas).contains_key("table:atlas_schema_revisions"));
}

#[test]
fn says_which_dialect_it_assumed_when_the_syntax_is_ambiguous() {
    let (extraction, diagnostics) = extract(
        &[("schema.sql", "CREATE TABLE plain (id integer PRIMARY KEY, name text);\n")],
        json!({}),
    );
    assert_eq!(extraction["metadata"]["dialect"]["name"], "postgresql");
    assert!(
        diagnostics.contains("Dialect: nothing in the files is only PostgreSQL's"),
        "{diagnostics}"
    );
    let (chosen, diagnostics) = extract(
        &[("schema.sql", "CREATE TABLE plain (id integer PRIMARY KEY);\n")],
        json!({"dialect": "sqlite"}),
    );
    assert_eq!(chosen["metadata"]["dialect"], json!({"name": "sqlite", "detected": false}));
    assert!(diagnostics.is_empty(), "{diagnostics}");
}

/// The `database` renderer's `sql-billing` scenario fixtures are the billing fixture's extractions, as the runner
/// normalizes them.
#[test]
fn the_database_renderer_scenario_is_this_extractor_s_output() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/billing");
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/database/fixtures");
    for (revision, name) in [("v1", "sql-billing-before.json"), ("v2", "sql-billing-after.json")] {
        let root = fixtures.join(revision).canonicalize().unwrap();
        let definition = json!({"id": "schema", "extractor": "sql-schema", "inputs": {}});
        let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
        let extraction = normalize_extraction(&testing::extract(&cx, collect).unwrap()).unwrap();
        testing::golden(&renderer.join(name), &extraction);
    }
}
