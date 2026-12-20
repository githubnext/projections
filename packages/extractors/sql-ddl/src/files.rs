//! Files: the SQL a revision's schema is in, found and put in the order it runs. Schema files (`schema.sql`, or those
//! `inputs.schema` names) come first, then each migration directory's migrations as its [`Layout`] runs them.

use crate::{Database, Dialect, Layout};
use anyhow::{Result, bail, ensure};
use projections_extractor_sdk::{Context, glob, parse_json, parse_yaml, strings, text};
use serde_json::Value;

/// Tables migration tools keep their own history in, left out of the schema by default.
pub const BOOKKEEPING: [&str; 12] = [
    "flyway_schema_history",
    "schema_version",
    "schema_migrations",
    "goose_db_version",
    "atlas_schema_revisions",
    "databasechangelog",
    "databasechangeloglock",
    "__diesel_schema_migrations",
    "_sqlx_migrations",
    "knex_migrations",
    "knex_migrations_lock",
    "ar_internal_metadata",
];

/// Whether `table` is a migration tool's bookkeeping ([`BOOKKEEPING`], in any schema and case) or SQLite's own.
pub fn bookkeeping(table: &str) -> bool {
    let name = table.rsplit('.').next().unwrap_or(table).to_ascii_lowercase();
    BOOKKEEPING.contains(&name.as_str()) || name.starts_with("sqlite_")
}

/// Whether a file declares the schema, changes it, or declares part of it in a project whose files have no order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Schema,
    Migration,
    /// A file of a declarative project (SSDT's): its tables, views and types are created before any file's other
    /// statements are applied, so a key, an index or a description in a file of its own finds its table.
    Declarative,
}

/// One file to apply: its path, the SQL of it that runs (a migration's up section, the file's other lines blank), its
/// version and its kind.
#[derive(Clone, Debug)]
pub struct SqlFile {
    pub path: String,
    pub sql: String,
    pub version: Option<String>,
    pub kind: Kind,
}

/// Directories whose files describe something other than the project's schema: tests, fixtures, vendored code.
const IGNORED: [&str; 10] = [
    "test",
    "tests",
    "spec",
    "fixtures",
    "examples",
    "testdata",
    "vendor",
    "third_party",
    "node_modules",
    "tmp",
];

/// The names of migration directories discovered without inputs: golang-migrate's, dbmate's, goose's and Atlas's
/// `migrations`, and Flyway's `db/migration`.
const MIGRATION_DIRECTORIES: [&str; 2] = ["migrations", "migration"];

/// The schema files discovered without inputs.
const SCHEMA_FILE: &str = "schema.sql";

/// An SSDT database project's file: its directory holds one `.sql` file per table, view and other object.
const SQLPROJ: &str = ".sqlproj";

/// The directories of an SSDT project's build output, and the deployment scripts whose statements change rows.
const SSDT_SKIPPED: [&str; 4] = ["bin", "obj", ".PreDeployment.", ".PostDeployment."];

/// The schema files of the SSDT project in `directory` (`""` at the root): every `.sql` file under it, by path, but its
/// build output and its pre- and post-deployment scripts.
fn ssdt(files: &[String], directory: &str) -> Vec<String> {
    let prefix = if directory.is_empty() {
        String::new()
    } else {
        format!("{directory}/")
    };
    let mut found: Vec<String> = files
        .iter()
        .filter(|f| f.ends_with(".sql") && f.starts_with(&prefix) && !ignored(f))
        .filter(|f| {
            let rest = &f[prefix.len()..];
            !SSDT_SKIPPED.iter().any(|skip| match skip.starts_with('.') {
                true => name(rest).contains(skip),
                false => rest.split('/').next() == Some(*skip),
            })
        })
        .cloned()
        .collect();
    found.sort();
    found
}

/// sqlc's configuration files, whose `schema` and `engine` say where the schema is and its dialect.
const SQLC: [&str; 3] = ["sqlc.yaml", "sqlc.yml", "sqlc.json"];

/// What the files stage looks for without inputs, anchoring the subject.
pub const DISCOVERED: [&str; 7] = [
    "**/*.sqlproj",
    "**/schema.sql",
    "**/migrations/*.sql",
    "**/migration/*.sql",
    "**/sqlc.yaml",
    "**/sqlc.yml",
    "**/sqlc.json",
];

/// The one sqlc configuration among `files` whose `schema` and `engine` the files stage reads without inputs: the only
/// `sqlc.yaml`, `sqlc.yml` or `sqlc.json` outside test, fixture and vendored directories. With none or several, it reads
/// none of them.
pub fn sqlc_config(files: &[String]) -> Option<&String> {
    let mut configs = files.iter().filter(|f| SQLC.contains(&name(f)) && !ignored(f));
    let config = configs.next()?;
    configs.next().is_none().then_some(config)
}

fn ignored(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|segment| IGNORED.contains(&segment))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `relative` joined to the directory `base` (`""` at the root), without `./`.
/// `relative` joined to the directory `base` (`""` at the root), its `.` and `..` resolved; a path that leaves the
/// project fails.
fn join(base: &str, relative: &str) -> Result<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                ensure!(
                    parts.pop().is_some(),
                    "{relative} (from {}) is outside the project",
                    if base.is_empty() { "." } else { base }
                );
            }
            _ => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

/// The files directly in `directory`.
fn in_directory<'f>(files: &'f [String], directory: &str) -> Vec<&'f String> {
    files.iter().filter(|file| parent(file) == directory).collect()
}

/// The migration directories among `files`: each named as [`MIGRATION_DIRECTORIES`] are, with SQL files directly in it,
/// outside ignored directories.
fn migration_directories(files: &[String]) -> Vec<String> {
    let mut found: Vec<String> = files
        .iter()
        .filter(|file| file.ends_with(".sql") && !ignored(file) && MIGRATION_DIRECTORIES.contains(&name(parent(file))))
        .map(|file| parent(file).to_owned())
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The paths an input names: a string or a list.
fn listed(value: &Value, label: &str) -> Result<Vec<String>> {
    let paths = match value {
        Value::String(path) => vec![path.clone()],
        other => strings(other, label)?,
    };
    ensure!(!paths.is_empty(), "{label} must name at least one path");
    paths.iter().map(|path| join("", path)).collect()
}

/// Where sqlc reads the schema from, and its engine: the first `sql` (version 2) or `packages` (version 1) entry of a
/// configuration, its `schema` paths relative to the configuration's directory.
fn sqlc(cx: &Context, path: &str) -> Result<(Vec<String>, Option<Dialect>)> {
    let source = cx.read_source(path)?;
    let config = match path.ends_with(".json") {
        true => parse_json(&source)?,
        false => parse_yaml(&source, path)?,
    };
    let entries = config["sql"].as_array().or_else(|| config["packages"].as_array());
    let entry = match entries.map(Vec::as_slice) {
        Some([entry]) => entry,
        Some([]) | None => bail!("{path} has no sql entry; set inputs.schema or inputs.migrations"),
        Some(several) => bail!(
            "{path} has {} sql entries, each its own schema; select one with inputs.schema or inputs.migrations (and inputs.dialect)",
            several.len()
        ),
    };
    let schema = match &entry["schema"] {
        Value::String(one) => vec![one.clone()],
        other => strings(other, &format!("{path}'s schema"))?,
    };
    let base = parent(path);
    let dialect = entry["engine"].as_str().and_then(Dialect::named);
    let paths = schema
        .iter()
        .map(|s| join(base, s).map_err(|error| anyhow::anyhow!("{path}'s schema: {error}")))
        .collect::<Result<Vec<_>>>()?;
    Ok((paths, dialect))
}

impl Database<'_> {
    /// The files stage: `inputs.schema` (files or globs) and `inputs.migrations` (directories); else what sqlc's
    /// configuration names; else an SSDT project's files; else the one migration directory, or the one `schema.sql`,
    /// outside test and vendored directories. Each group of migrations is ordered by `inputs.layout`, or the layout its
    /// files show.
    pub fn read_files(&mut self) -> Result<()> {
        let cx = self.cx;
        let files = cx.files()?;
        let inputs = &cx.definition()["inputs"];
        if let Some(exclude) = inputs.get("exclude") {
            let patterns = strings(exclude, "inputs.exclude")?
                .iter()
                .map(|pattern| glob(pattern))
                .collect::<Result<Vec<_>>>()?;
            let rules = std::mem::take(&mut self.rules);
            self.rules = rules.excluding(move |table| patterns.iter().any(|pattern| pattern.is_match(table)));
        }
        // Schema files, and groups of migrations, each a directory's files or the files sqlc names, ordered by layout.
        let (mut schemas, mut groups): (Vec<String>, Vec<Vec<String>>) = (Vec::new(), Vec::new());
        let mut kind = crate::Kind::Schema;
        match (inputs.get("schema"), inputs.get("migrations")) {
            (None, None) => {
                if self.discover(files, &mut schemas, &mut groups)? {
                    kind = crate::Kind::Declarative;
                }
            }
            (schema, migrations) => {
                for path in schema.map(|s| listed(s, "inputs.schema")).transpose()?.unwrap_or_default() {
                    match path.contains(['*', '?']) {
                        true => {
                            let pattern = glob(&path)?;
                            if cx.subject_matches(&path, files)? {
                                schemas.extend(files.iter().filter(|f| pattern.is_match(f)).cloned());
                            }
                        }
                        // A revision before the schema existed has no tables.
                        false => {
                            if cx.subject_exists(&path)? {
                                schemas.push(path);
                            }
                        }
                    }
                }
                for directory in migrations.map(|m| listed(m, "inputs.migrations")).transpose()?.unwrap_or_default() {
                    if cx.subject_matches(&format!("{directory}/*"), files)? {
                        groups.push(in_directory(files, &directory).into_iter().cloned().collect());
                    }
                }
            }
        }
        for path in schemas {
            let sql = cx.read_source(&path)?;
            self.files.push(crate::SqlFile {
                path,
                sql,
                version: None,
                kind,
            });
        }
        let layout = match inputs.get("layout") {
            Some(name) => {
                let name = text(name, "inputs.layout")?;
                let names: Vec<&str> = Layout::ALL.iter().map(|l| l.name()).collect();
                let Some(layout) = Layout::named(name) else {
                    bail!("inputs.layout is {name}; it can be {}", names.join(", "));
                };
                Some(layout)
            }
            None => None,
        };
        for group in groups {
            let found = group
                .iter()
                .filter(|file| file.ends_with(".sql") || file.ends_with(".go") || name(file) == "atlas.sum")
                .map(|file| match file.ends_with(".sql") {
                    true => Ok((file.clone(), cx.read_source(file)?)),
                    false => Ok((file.clone(), String::new())),
                })
                .collect::<Result<Vec<_>>>()?;
            let layout = layout.unwrap_or_else(|| Layout::detect(&found));
            self.layout = Some(layout);
            let ordered = layout.order(&found);
            self.ignored.extend(ordered.ignored);
            self.files.extend(ordered.migrations.into_iter().map(|migration| crate::SqlFile {
                path: migration.path,
                sql: migration.sql,
                version: migration.version,
                kind: crate::Kind::Migration,
            }));
        }
        Ok(())
    }

    /// The schema files and groups of migrations found without inputs; whether the schema files are a declarative
    /// project's.
    fn discover(&mut self, files: &[String], schemas: &mut Vec<String>, groups: &mut Vec<Vec<String>>) -> Result<bool> {
        let cx = self.cx;
        if let Some(config) = sqlc_config(files) {
            cx.subject_found(config, true);
            let (paths, dialect) = sqlc(cx, config)?;
            self.dialect = self.dialect.or(dialect);
            // sqlc reads what it names as one schema: its files, and its directories' files, which are migrations
            // whose up sections it reads, as their layout orders them.
            let mut named = Vec::new();
            for path in paths {
                match files.contains(&path) {
                    true => named.push(path),
                    false if files.iter().any(|f| parent(f) == path) => named.extend(in_directory(files, &path).into_iter().cloned()),
                    // A path sqlc names that the revision doesn't have yet.
                    false => cx.subject_found(&path, false),
                }
            }
            if !named.is_empty() {
                groups.push(named);
            }
            return Ok(false);
        }
        let projects: Vec<&String> = files.iter().filter(|f| f.ends_with(SQLPROJ) && !ignored(f)).collect();
        if let [project] = projects.as_slice() {
            cx.subject_found(project, true);
            schemas.extend(ssdt(files, parent(project)));
            return Ok(true);
        }
        let found = migration_directories(files);
        let schema_files: Vec<&String> = files
            .iter()
            .filter(|f| name(f) == SCHEMA_FILE && !ignored(f) && !found.iter().any(|d| d == parent(f)))
            .collect();
        let listed: Vec<String> = files
            .iter()
            .filter(|f| schema_files.contains(f) || f.ends_with(".sql") && found.iter().any(|d| d == parent(f)))
            .cloned()
            .collect();
        cx.subject_matches_any(&DISCOVERED, &listed)?;
        match (found.as_slice(), schema_files.as_slice()) {
            ([directory], _) => groups.push(in_directory(files, directory).into_iter().cloned().collect()),
            ([], [file]) => schemas.push((*file).clone()),
            ([], []) => {}
            ([], several) => {
                let names: Vec<&str> = several.iter().map(|f| f.as_str()).collect();
                bail!(
                    "The repository has more than one schema.sql ({}); select one with inputs.schema",
                    names.join(", ")
                );
            }
            (several, _) => bail!(
                "The repository has more than one migration directory ({}); select one with inputs.migrations",
                several.join(", ")
            ),
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookkeeping_tables_are_known_in_any_schema_and_case() {
        assert!(bookkeeping("flyway_schema_history"));
        assert!(bookkeeping("public.GOOSE_DB_VERSION"));
        assert!(bookkeeping("sqlite_sequence"));
        assert!(!bookkeeping("users"));
    }

    #[test]
    fn migration_directories_are_found_outside_tests() {
        let files: Vec<String> = [
            "db/migrations/001_users.sql",
            "db/migrations/002_posts.sql",
            "src/main/resources/db/migration/V1__init.sql",
            "tests/fixtures/migrations/001.sql",
            "app/migrations/0001_initial.py",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(migration_directories(&files), ["db/migrations", "src/main/resources/db/migration"]);
        assert_eq!(join("api", "./db/schema.sql").unwrap(), "api/db/schema.sql");
        assert_eq!(join("services/api", "../../db/migrations").unwrap(), "db/migrations");
        assert!(
            join("services/api", "../../../shared")
                .unwrap_err()
                .to_string()
                .contains("outside the project")
        );
    }
}
