//! sql-schema's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_sql_schema::collect;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap()
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/goldens");
    fs::create_dir_all(&goldens).unwrap();
    let root = root.canonicalize().unwrap();
    let files = repository_files(&root).unwrap();
    let definition = json!({"id": "subject", "extractor": EXTRACTOR, "inputs": inputs});
    let cx = testing::context(&root, definition).with_files(files);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

const EXTRACTOR: &str = "sql-schema";

#[test]
fn every_fixture_and_input_writes_its_golden_output() {
    let fixtures = fixtures();
    check("billing-v1", &fixtures.join("billing/v1"), json!({}));
    check("billing-v2", &fixtures.join("billing/v2"), json!({}));
    check("catalog", &fixtures.join("catalog"), json!({}));
    check("notes", &fixtures.join("notes"), json!({}));
    check("inventory", &fixtures.join("inventory"), json!({}));
    check("sqlc", &fixtures.join("sqlc"), json!({}));
    check("crm-v1", &fixtures.join("crm/v1"), json!({}));
    check("crm-v2", &fixtures.join("crm/v2"), json!({}));
    check("library-v1", &fixtures.join("library/v1"), json!({}));
    check("library-v2", &fixtures.join("library/v2"), json!({}));
    check("warehouse", &fixtures.join("warehouse"), json!({}));
    check("renames", &fixtures.join("renames"), json!({}));
    // A Reylo Migrate project: its schema.sql; then its migrations, in the order its lock lists them.
    check("journal-v1", &fixtures.join("journal/v1"), json!({}));
    check("journal-v2", &fixtures.join("journal/v2"), json!({}));
    check(
        "journal-v2-migrations",
        &fixtures.join("journal/v2"),
        json!({"migrations": "reylo/migrations"}),
    );
    // A misspelt ADD COLUMN and type, reported as columns of unknown types; then those the database has named.
    check("orders", &fixtures.join("orders"), json!({}));
    check(
        "orders-types",
        &fixtures.join("orders"),
        json!({"types": ["varchr", "public.oops"]}),
    );
    // Chosen rather than discovered: the dialect, the layout and tables left out.
    check(
        "catalog-inputs",
        &fixtures.join("catalog"),
        json!({"migrations": "src/main/resources/db/migration", "layout": "flyway", "dialect": "mariadb", "exclude": ["product_*"]}),
    );
    check("inventory-glob", &fixtures.join("inventory"), json!({"schema": "db/*.sql"}));
    check("unknown-dialect", &fixtures.join("inventory"), json!({"dialect": "db2"}));
    check("unknown-layout", &fixtures.join("billing/v1"), json!({"layout": "sqitch"}));
}

#[test]
fn a_repository_without_sql_is_absent_and_one_with_several_schemas_asks_for_one() {
    let root = tempfile::tempdir().unwrap();
    check("empty", root.path(), json!({}));
    write(root.path(), "api/schema.sql", "CREATE TABLE a (id int);\n");
    write(root.path(), "worker/schema.sql", "CREATE TABLE b (id int);\n");
    check("several-schemas", root.path(), json!({}));
    write(root.path(), "api/migrations/1_a.sql", "CREATE TABLE a (id int);\n");
    write(root.path(), "worker/migrations/1_b.sql", "CREATE TABLE b (id int);\n");
    check("several-directories", root.path(), json!({}));
    // A schema file the revision doesn't have yet: no tables, and absent.
    check("schema-missing", root.path(), json!({"schema": "db/schema.sql"}));
    // sqlc's configuration with more than one schema: which to read is the definition's to say.
    write(
        root.path(),
        "sqlc.yaml",
        "version: \"2\"\nsql:\n  - engine: postgresql\n    schema: api/schema.sql\n  - engine: mysql\n    schema: worker/schema.sql\n",
    );
    check("sqlc-several", root.path(), json!({}));
}

/// The unknown columns `schema.sql` with `inputs` has, by `table.column type`.
fn unknown_types(sql: &str, inputs: Value) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "schema.sql", sql);
    let files = repository_files(root.path()).unwrap();
    let definition = json!({"id": "subject", "extractor": EXTRACTOR, "inputs": inputs});
    let cx = testing::context(root.path(), definition).with_files(files);
    let extraction = testing::extract(&cx, collect).unwrap();
    extraction["metadata"]["unknownTypes"]
        .as_array()
        .map(|columns| {
            columns
                .iter()
                .map(|u| {
                    format!(
                        "{}.{} {}",
                        u["table"].as_str().unwrap(),
                        u["column"].as_str().unwrap(),
                        u["type"].as_str().unwrap()
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn syntax_other_dialects_share_doesnt_turn_the_type_check_on() {
    // SQL Server's, SQLite's and Redshift's DDL with `DOUBLE PRECISION` is detected as PostgreSQL, but nothing only
    // PostgreSQL writes shows it, so its types aren't checked.
    for sql in [
        "CREATE TABLE t (a sysname, b double precision);",
        "CREATE TABLE t (a something, b double precision);",
        "CREATE TABLE `t` (`a` something);",
    ] {
        assert_eq!(unknown_types(sql, json!({})), Vec::<String>::new(), "{sql}");
    }
    // A signal only PostgreSQL writes, or the dialect chosen, checks them.
    let typo = "CREATE TABLE t (a varchr(20), b double precision);";
    assert_eq!(
        unknown_types(&format!("{typo} CREATE TABLE u (b jsonb);"), json!({})),
        ["t.a varchr"]
    );
    assert_eq!(unknown_types(typo, json!({"dialect": "postgresql"})), ["t.a varchr"]);
}
