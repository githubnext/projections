//! sql-schema against real databases: each test migration replayed through PostgreSQL and SQLite and compared with
//! the model sql-schema makes of the same SQL, so a place where it re-implements a database differently fails here
//! rather than in review.
//!
//! A case is a fixture of `tests/fixtures` whose dialect is PostgreSQL or SQLite, or a script in `cases/` whose first
//! line names its dialect (`-- dialect: sqlite`). Each runs through sql-schema's own pipeline, which records the SQL it
//! applied, file by file; the same SQL then runs in a new database, statement by statement, going on past one the
//! database rejects as the model does. Both schemas are brought to the same [`facts::Facts`] and compared; a difference
//! fails unless `known-divergences.txt` lists it with a reason, and a listed one that no longer differs fails too.
//!
//! SQLite needs the `sqlite3` shell. PostgreSQL needs `initdb`, `pg_ctl` and `psql` (on `PATH`, or in
//! `PROJECTIONS_SQL_POSTGRES_BIN`): the test starts a server of its own in a temporary directory, listening only on a
//! Unix socket there, and stops and removes it when it ends. `PROJECTIONS_SQL_POSTGRES_URL` names a throwaway server to
//! use instead, which needs only `psql`. A missing program skips the test with a message, but with
//! `PROJECTIONS_SQL_DATABASES=1` (CI's `sql-databases` job) fails it; other CI jobs leave the test to that one.

mod facts;
mod known;
mod model;
mod postgres;
mod run;
mod shape;
mod sqlite;

use facts::{Divergence, diff};
use postgres::Postgres;
use projections_extractor_sql_ddl::Dialect;
use serde_json::{Value, json};
use shape::Engine;
use sqlite::Sqlite;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Set to `1` where the databases must run: a missing program fails rather than skips.
const REQUIRED: &str = "PROJECTIONS_SQL_DATABASES";

/// A case: a repository and the definition's inputs.
struct Case {
    name: String,
    root: PathBuf,
    inputs: Value,
    /// A script's repository, removed with the case.
    _directory: Option<tempfile::TempDir>,
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The fixtures, as `output.rs` extracts them (those in another dialect are left out when they're replayed), then the
/// scripts in `cases/`.
fn corpus() -> Vec<Case> {
    const FIXTURES: [(&str, &str); 12] = [
        ("billing-v1", "billing/v1"),
        ("billing-v2", "billing/v2"),
        ("notes", "notes"),
        ("inventory", "inventory"),
        ("renames", "renames"),
        ("journal-v1", "journal/v1"),
        ("journal-v2", "journal/v2"),
        ("orders", "orders"),
        ("catalog", "catalog"),
        ("sqlc", "sqlc"),
        ("crm-v2", "crm/v2"),
        ("library-v2", "library/v2"),
    ];
    let mut cases: Vec<Case> = FIXTURES
        .iter()
        .map(|(name, directory)| Case {
            name: (*name).to_owned(),
            root: fixtures().join(directory),
            inputs: json!({}),
            _directory: None,
        })
        .collect();
    cases.push(Case {
        name: "journal-v2-migrations".into(),
        root: fixtures().join("journal/v2"),
        inputs: json!({"migrations": "reylo/migrations"}),
        _directory: None,
    });
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/databases/cases");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&scripts)
        .map(|entries| entries.filter_map(|entry| Some(entry.ok()?.path())).collect())
        .unwrap_or_default();
    paths.sort();
    for path in paths.into_iter().filter(|path| path.extension().is_some_and(|e| e == "sql")) {
        let sql = std::fs::read_to_string(&path).unwrap();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let dialect = sql
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("-- dialect:"))
            .map(str::trim)
            .unwrap_or_else(|| panic!("{}: its first line is `-- dialect: <postgresql or sqlite>`", path.display()));
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("schema.sql"), &sql).unwrap();
        cases.push(Case {
            name: format!("cases/{name}"),
            root: directory.path().to_owned(),
            inputs: json!({"schema": "schema.sql", "dialect": dialect}),
            _directory: Some(directory),
        });
    }
    cases
}

/// One engine to run cases in.
enum Runner {
    Postgres(Postgres),
    Sqlite(Sqlite),
}

impl Runner {
    fn run(&mut self, files: &[(String, String)]) -> run::Ran {
        match self {
            Runner::Postgres(postgres) => postgres.run(files),
            Runner::Sqlite(sqlite) => sqlite.run(files),
        }
    }
}

/// What a case found: its divergences, and the statements the database rejected, which may explain them.
struct Found {
    case: String,
    divergences: Vec<Divergence>,
    errors: Vec<String>,
}

/// Whether the test must run, or may skip with `reason`: a missing program skips it locally, fails it where
/// [`REQUIRED`] is set, and in CI's other jobs it's left to the one that sets it.
fn skip(engine: Engine, missing: Option<String>) -> bool {
    let required = std::env::var(REQUIRED).as_deref() == Ok("1");
    if !required && std::env::var_os("CI").is_some() {
        eprintln!("{}: skipped; CI runs it in the sql-databases job ({REQUIRED}=1)", engine.name());
        return true;
    }
    match missing {
        Some(missing) if required => panic!("{}: {missing}, and {REQUIRED}=1 requires it", engine.name()),
        Some(missing) => {
            eprintln!("{}: skipped: {missing}", engine.name());
            true
        }
        None => false,
    }
}

fn agrees_with_the_model(engine: Engine) {
    let missing = match engine {
        Engine::Postgres => Postgres::missing(),
        Engine::Sqlite => (!Sqlite::available()).then(|| format!("{} not found on PATH; install SQLite", sqlite::PROGRAM)),
    };
    if skip(engine, missing) {
        return;
    }
    let (mut runner, version, shown) = match engine {
        Engine::Postgres => {
            let postgres = Postgres::start();
            let version = postgres.version();
            (Runner::Postgres(postgres), version, format!("PostgreSQL {version}"))
        }
        Engine::Sqlite => (Runner::Sqlite(Sqlite::new()), 0, format!("SQLite {}", Sqlite::version())),
    };
    let dialect = match engine {
        Engine::Postgres => Dialect::Postgres,
        Engine::Sqlite => Dialect::Sqlite,
    };
    let mut found = Vec::new();
    let mut ran = Vec::new();
    for case in corpus() {
        let Some(replayed) = model::replay(&case.root, case.inputs.clone()) else {
            continue;
        };
        if replayed.dialect != dialect {
            continue;
        }
        let database = runner.run(&replayed.files);
        let divergences = diff(&model::shape(&replayed.extraction).facts(engine), &database.shape.facts(engine));
        ran.push(case.name.clone());
        found.push(Found {
            case: case.name,
            divergences,
            errors: database.errors,
        });
    }
    drop(runner);
    report(engine, version, &shown, &ran, &found);
}

/// Fails with what's new and what's fixed against the known divergences, or prints how many it knows of.
fn report(engine: Engine, version: u32, shown: &str, ran: &[String], found: &[Found]) {
    let known: Vec<known::Known> = known::load().into_iter().filter(|k| k.of(engine.name(), version)).collect();
    let is_known = |case: &str, divergence: &Divergence| known.iter().any(|k| k.case == case && k.path == divergence.path);
    let mut message = String::new();
    for item in found {
        let new: Vec<&Divergence> = item.divergences.iter().filter(|d| !is_known(&item.case, d)).collect();
        if new.is_empty() {
            continue;
        }
        let _ = writeln!(message, "\n{} in {shown}:", item.case);
        for divergence in &new {
            let _ = writeln!(message, "  {divergence}");
        }
        for error in &item.errors {
            let _ = writeln!(message, "  (the database rejected {error})");
        }
        for divergence in &new {
            let _ = writeln!(
                message,
                "  known-divergences.txt, if it's a known gap: {}{SEPARATOR}{}{SEPARATOR}{}{SEPARATOR}<why>",
                item.case,
                engine.name(),
                divergence.path,
                SEPARATOR = known::SEPARATOR
            );
        }
    }
    let fixed: Vec<&known::Known> = known
        .iter()
        .filter(|k| {
            let case = found.iter().find(|item| item.case == k.case);
            !ran.contains(&k.case) || !case.is_some_and(|item| item.divergences.iter().any(|d| d.path == k.path))
        })
        .collect();
    for known in &fixed {
        let _ = writeln!(
            message,
            "\nknown-divergences.txt:{}: {} no longer diverges in {shown} ({}, listed because {}); remove the line",
            known.line, known.case, known.path, known.reason
        );
    }
    let listed = known.len() - fixed.len();
    assert!(
        message.is_empty(),
        "sql-schema's model and {shown} disagree (tests/databases/main.rs explains the harness):{message}"
    );
    eprintln!(
        "{shown}: {} cases, no new divergences from the model; {listed} known (known-divergences.txt)",
        ran.len()
    );
}

#[test]
fn postgresql_agrees_with_the_model() {
    agrees_with_the_model(Engine::Postgres);
}

#[test]
fn sqlite_agrees_with_the_model() {
    agrees_with_the_model(Engine::Sqlite);
}
