//! `sql-schema` proposals set `inputs.dialect` when the application names its database: its one database driver, ORM
//! provider or adapter (`pg` in `package.json`, Prisma's `provider = "postgresql"`, `gem "mysql2"`, `psycopg`,
//! `github.com/jackc/pgx`, `org.postgresql`, `Npgsql`). The extractor then checks column types (its unknown-type
//! warning) even when the SQL shows nothing only that dialect writes, where it would otherwise assume the dialect and
//! not check them. Only exactly one database family sets it: none, or several (a SQLite test database beside the
//! production one, an H2 in-memory database), leaves the extractor to detect the dialect as before. Manifests in test,
//! fixture, example and vendored directories don't count.

use super::committed::Committed;
use super::policies::Policy;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) const EXTRACTOR: &str = "sql-schema";

pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR).prepare(|definition, scan, _, adopted| {
    if let Some(dialect) = proposed_dialect(definition, adopted, scan.listing.files, scan.committed) {
        definition["inputs"]["dialect"] = json!(dialect);
    }
    None
})];

/// A database family a manifest names: one of `sql-schema`'s dialects (`inputs.dialect`), or a database it doesn't
/// read (H2, CockroachDB), which makes the families ambiguous all the same.
const OTHER: &str = "other";

/// npm packages that are database drivers, and their families.
const NPM: &[(&str, &str)] = &[
    ("pg", "postgresql"),
    ("postgres", "postgresql"),
    ("pg-promise", "postgresql"),
    ("@neondatabase/serverless", "postgresql"),
    ("@vercel/postgres", "postgresql"),
    ("mysql", "mysql"),
    ("mysql2", "mysql"),
    ("mariadb", "mysql"),
    ("sqlite3", "sqlite"),
    ("better-sqlite3", "sqlite"),
    ("@libsql/client", "sqlite"),
    ("mssql", "sqlserver"),
    ("tedious", "sqlserver"),
    ("oracledb", "oracle"),
];

/// Gems that are database drivers or Active Record adapters, and their families.
const GEMS: &[(&str, &str)] = &[
    ("pg", "postgresql"),
    ("mysql2", "mysql"),
    ("trilogy", "mysql"),
    ("sqlite3", "sqlite"),
    ("activerecord-sqlserver-adapter", "sqlserver"),
    ("activerecord-oracle_enhanced-adapter", "oracle"),
];

/// PyPI distributions that are database drivers, by their normalized names, and their families.
const PYPI: &[(&str, &str)] = &[
    ("psycopg", "postgresql"),
    ("psycopg2", "postgresql"),
    ("psycopg2-binary", "postgresql"),
    ("asyncpg", "postgresql"),
    ("mysqlclient", "mysql"),
    ("pymysql", "mysql"),
    ("mysql-connector-python", "mysql"),
    ("aiomysql", "mysql"),
    ("aiosqlite", "sqlite"),
    ("cx-oracle", "oracle"),
    ("oracledb", "oracle"),
    ("pymssql", "sqlserver"),
];

/// Text in a Go, Maven, Gradle or .NET manifest that names a driver, and its family.
const DRIVERS: &[(&str, &str)] = &[
    // Go modules
    ("github.com/jackc/pgx", "postgresql"),
    ("github.com/lib/pq", "postgresql"),
    ("gorm.io/driver/postgres", "postgresql"),
    ("github.com/go-sql-driver/mysql", "mysql"),
    ("gorm.io/driver/mysql", "mysql"),
    ("github.com/mattn/go-sqlite3", "sqlite"),
    ("modernc.org/sqlite", "sqlite"),
    ("gorm.io/driver/sqlite", "sqlite"),
    ("github.com/microsoft/go-mssqldb", "sqlserver"),
    ("github.com/denisenkom/go-mssqldb", "sqlserver"),
    ("gorm.io/driver/sqlserver", "sqlserver"),
    ("github.com/godror/godror", "oracle"),
    // Maven and Gradle coordinates
    ("org.postgresql", "postgresql"),
    ("mysql-connector-j", "mysql"),
    ("mysql-connector-java", "mysql"),
    ("org.mariadb.jdbc", "mysql"),
    ("org.xerial:sqlite-jdbc", "sqlite"),
    ("<artifactId>sqlite-jdbc<", "sqlite"),
    ("mssql-jdbc", "sqlserver"),
    ("com.oracle.database.jdbc", "oracle"),
    ("com.h2database", OTHER),
    ("org.hsqldb", OTHER),
    ("org.apache.derby", OTHER),
    // NuGet
    ("\"Npgsql", "postgresql"),
    ("\"Pomelo.EntityFrameworkCore.MySql", "mysql"),
    ("\"MySqlConnector", "mysql"),
    ("\"MySql.Data", "mysql"),
    ("\"MySql.EntityFrameworkCore", "mysql"),
    ("\"Microsoft.EntityFrameworkCore.SqlServer", "sqlserver"),
    ("\"Microsoft.Data.SqlClient", "sqlserver"),
    ("\"System.Data.SqlClient", "sqlserver"),
    ("\"Microsoft.EntityFrameworkCore.Sqlite", "sqlite"),
    ("\"Microsoft.Data.Sqlite", "sqlite"),
    ("\"Oracle.ManagedDataAccess", "oracle"),
    ("\"Oracle.EntityFrameworkCore", "oracle"),
];

/// Prisma's datasource providers and their families.
const PRISMA_PROVIDERS: &[(&str, &str)] = &[
    ("postgresql", "postgresql"),
    ("postgres", "postgresql"),
    ("mysql", "mysql"),
    ("sqlite", "sqlite"),
    ("sqlserver", "sqlserver"),
    ("cockroachdb", OTHER),
];

/// Directories whose manifests describe something other than the application: tests, fixtures, examples, vendored code.
const IGNORED: &[&str] = &[
    "test",
    "tests",
    "spec",
    "fixtures",
    "testdata",
    "example",
    "examples",
    "samples",
    "vendor",
    "third_party",
    "node_modules",
];

/// The dialect to propose for `definition`, unless it (or the authored definition that adopts it, `adopted`) names
/// one: the one database family the manifests among `files` name.
fn proposed_dialect(definition: &Value, adopted: Option<&Value>, files: &[String], committed: &Committed) -> Option<&'static str> {
    let named = |definition: &Value| definition["inputs"].get("dialect").is_some();
    if named(definition) || adopted.is_some_and(named) {
        return None;
    }
    let mut families = BTreeSet::new();
    for file in files.iter().filter(|file| !ignored(file)) {
        let Some(read) = reader(file) else { continue };
        let Some(text) = committed.text(file) else { continue };
        families.extend(read(&text));
    }
    match families.into_iter().collect::<Vec<_>>().as_slice() {
        [only] if *only != OTHER => Some(only),
        _ => None,
    }
}

/// Whether `file` is in a directory that describes something other than the application.
fn ignored(file: &str) -> bool {
    file.split('/').rev().skip(1).any(|directory| IGNORED.contains(&directory))
}

/// The families a manifest's text names.
type Reader = fn(&str) -> Vec<&'static str>;

/// How `file` names its database, when it is a manifest this reads.
fn reader(file: &str) -> Option<Reader> {
    let name = file.rsplit('/').next().unwrap_or(file);
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "package.json" => Some(npm),
        "gemfile" => Some(gems),
        "pyproject.toml" | "pipfile" => Some(python),
        "go.mod" | "pom.xml" | "build.gradle" | "build.gradle.kts" => Some(drivers),
        _ if lower.ends_with(".prisma") => Some(prisma),
        _ if lower.starts_with("requirements") && lower.ends_with(".txt") => Some(python),
        _ if lower.ends_with(".csproj") || lower.ends_with(".fsproj") || name == "Directory.Packages.props" => Some(drivers),
        _ => None,
    }
}

/// The family `table` gives the package `name`.
fn family(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(known, _)| *known == name).map(|(_, family)| *family)
}

/// `package.json`'s dependencies (not its devDependencies, where a test database is).
fn npm(text: &str) -> Vec<&'static str> {
    let Ok(manifest) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    ["dependencies", "optionalDependencies", "peerDependencies"]
        .iter()
        .filter_map(|section| manifest[section].as_object())
        .flat_map(|dependencies| dependencies.keys().filter_map(|name| family(NPM, name)))
        .collect()
}

/// A Gemfile's `gem "name"` lines.
fn gems(text: &str) -> Vec<&'static str> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("gem")?.trim_start();
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            family(GEMS, rest[1..].split(quote).next()?)
        })
        .collect()
}

/// The requirements a requirements file, `pyproject.toml` or Pipfile names: each line's leading name (a requirement
/// line, or a `name = ...` key), and each quoted string's (`"psycopg[binary]>=3"`), normalized as PyPI normalizes them.
fn python(text: &str) -> Vec<&'static str> {
    let name = |text: &str| -> Option<&'static str> {
        let end = text
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
            .unwrap_or(text.len());
        family(PYPI, &text[..end].to_ascii_lowercase().replace(['_', '.'], "-"))
    };
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .flat_map(|line| {
            let quoted = line.split('"').skip(1).step_by(2).filter_map(name);
            std::iter::once(line).filter_map(name).chain(quoted).collect::<Vec<_>>()
        })
        .collect()
}

/// The drivers a Go, Maven, Gradle or .NET manifest names, by the text that names each.
fn drivers(text: &str) -> Vec<&'static str> {
    DRIVERS
        .iter()
        .filter(|(names, _)| text.contains(names))
        .map(|(_, family)| *family)
        .collect()
}

/// A Prisma schema's datasource `provider`.
fn prisma(text: &str) -> Vec<&'static str> {
    let Some(datasource) = text.find("datasource") else {
        return Vec::new();
    };
    let block = &text[datasource..];
    let block = &block[..block.find('}').unwrap_or(block.len())];
    block
        .lines()
        .filter_map(|line| {
            let value = line.trim().strip_prefix("provider")?.trim_start().strip_prefix('=')?.trim();
            let value = value.trim_matches('"');
            PRISMA_PROVIDERS.iter().find(|(name, _)| *name == value).map(|(_, family)| *family)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The dialect proposed for a repository of `files` (path, contents).
    fn proposed(files: &[(&str, &str)]) -> Option<&'static str> {
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        let listed: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        let project: &Path = root.path();
        let committed = Committed::working_tree(project);
        proposed_dialect(&json!({"extractor": EXTRACTOR}), None, &listed, &committed)
    }

    const SQL: (&str, &str) = ("migrations/001_orders.sql", "CREATE TABLE orders (id uuid PRIMARY KEY);");

    #[test]
    fn the_applications_one_database_driver_names_the_dialect() {
        let cases: [(&str, &str, &str); 8] = [
            (
                "package.json",
                r#"{"dependencies": {"@nestjs/core": "10", "pg": "8"}}"#,
                "postgresql",
            ),
            (
                "prisma/schema.prisma",
                "datasource db {\n  provider = \"mysql\"\n  url = env(\"URL\")\n}\n",
                "mysql",
            ),
            (
                "Gemfile",
                "source 'https://rubygems.org'\ngem 'rails'\ngem \"pg\", \"~> 1.5\"\n",
                "postgresql",
            ),
            ("requirements.txt", "Django==5.0\npsycopg[binary]>=3.1\n", "postgresql"),
            (
                "pyproject.toml",
                "[project]\ndependencies = [\"fastapi\", \"mysqlclient>=2\"]\n",
                "mysql",
            ),
            (
                "go.mod",
                "module x\n\nrequire (\n\tgithub.com/jackc/pgx/v5 v5.5.0\n)\n",
                "postgresql",
            ),
            (
                "pom.xml",
                "<dependency><groupId>com.microsoft.sqlserver</groupId><artifactId>mssql-jdbc</artifactId></dependency>",
                "sqlserver",
            ),
            (
                "src/Api/Api.csproj",
                "<PackageReference Include=\"Npgsql.EntityFrameworkCore.PostgreSQL\" Version=\"8\" />",
                "postgresql",
            ),
        ];
        for (path, text, dialect) in cases {
            assert_eq!(proposed(&[SQL, (path, text)]), Some(dialect), "{path}");
        }
    }

    #[test]
    fn none_or_several_families_leave_the_dialect_to_detection() {
        assert_eq!(proposed(&[SQL]), None);
        // A production and a test database, an unsupported one, and npm's dev dependencies.
        let both = r#"{"dependencies": {"pg": "8", "better-sqlite3": "9"}}"#;
        assert_eq!(proposed(&[SQL, ("package.json", both)]), None);
        let h2 = "<artifactId>postgresql</artifactId><groupId>org.postgresql</groupId><groupId>com.h2database</groupId>";
        assert_eq!(proposed(&[SQL, ("pom.xml", h2)]), None);
        let cockroach = "datasource db {\n  provider = \"cockroachdb\"\n}\n";
        assert_eq!(proposed(&[SQL, ("schema.prisma", cockroach)]), None);
        let dev = r#"{"dependencies": {"pg": "8"}, "devDependencies": {"sqlite3": "5"}}"#;
        assert_eq!(proposed(&[SQL, ("package.json", dev)]), Some("postgresql"));
        // Prose that mentions a database names no requirement.
        let prose = "[project]\ndescription = \"Talks to postgres\"\ndependencies = [\"mysqlclient>=2\"]\n";
        assert_eq!(proposed(&[SQL, ("pyproject.toml", prose)]), Some("mysql"));
        // An example application's driver doesn't count.
        let example = ("examples/mysql/package.json", r#"{"dependencies": {"mysql2": "3"}}"#);
        assert_eq!(
            proposed(&[SQL, ("package.json", r#"{"dependencies": {"pg": "8"}}"#), example]),
            Some("postgresql")
        );
    }

    #[test]
    fn a_definition_that_names_its_dialect_keeps_it() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("package.json"), r#"{"dependencies": {"pg": "8"}}"#).unwrap();
        let committed = Committed::working_tree(root.path());
        let files = ["package.json".to_owned()];
        let adopted = json!({"extractor": EXTRACTOR, "inputs": {"dialect": "sqlite"}});
        assert_eq!(proposed_dialect(&json!({}), Some(&adopted), &files, &committed), None);
        assert_eq!(proposed_dialect(&json!({}), None, &files, &committed), Some("postgresql"));
    }
}
