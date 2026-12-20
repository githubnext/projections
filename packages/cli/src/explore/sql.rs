//! `sql-schema` proposals set `inputs.dialect` when the application names its database: its one database driver, ORM
//! provider or adapter (`pg` in `package.json`, Prisma's `provider = "postgresql"`, `gem "mysql2"`, `psycopg`,
//! `github.com/jackc/pgx`, `org.postgresql`, `Npgsql`). The extractor then checks column types (its unknown-type
//! warning) even when the SQL shows nothing only that dialect writes, where it would otherwise assume the dialect and
//! not check them. Only exactly one database family sets it: none, or several (a SQLite test database beside the
//! production one, an H2 in-memory database), leaves the extractor to detect the dialect as before. Manifests in test,
//! fixture, example and vendored directories don't count.

use super::committed::Committed;
use super::policies::Policy;
use manifests::{OTHER, reader};
use projections_extractor_catalog::candidacy::sqlc_config;
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod manifests;

pub(super) const EXTRACTOR: &str = "sql-schema";

pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR).prepare(|definition, scan, _, adopted| {
    if let Some(dialect) = proposed_dialect(definition, adopted, scan.listing.files, scan.committed) {
        definition["inputs"]["dialect"] = json!(dialect);
    }
    None
})];

/// Directories whose manifests describe something other than the application: tests, fixtures, examples, vendored code.
const IGNORED: &[&str] = &[
    "test",
    "tests",
    "spec",
    "fixture",
    "fixtures",
    "testdata",
    "example",
    "examples",
    "sample",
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
    // The sqlc configuration the extractor reads chooses the dialect by its `engine`; with none it reads, the manifests
    // say.
    if sqlc_config(files).is_some() {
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
        let h2 = "<dependency><groupId>org.postgresql</groupId><artifactId>postgresql</artifactId></dependency>\
                  <dependency><groupId>com.h2database</groupId><artifactId>h2</artifactId><scope>test</scope></dependency>";
        let postgres_only = "<dependency><groupId>org.postgresql</groupId><artifactId>postgresql</artifactId></dependency>";
        assert_eq!(proposed(&[SQL, ("pom.xml", postgres_only)]), Some("postgresql"));
        assert_eq!(proposed(&[SQL, ("pom.xml", h2)]), None);
        let cockroach = "datasource db {\n  provider = \"cockroachdb\"\n}\n";
        assert_eq!(proposed(&[SQL, ("schema.prisma", cockroach)]), None);
        let dev = r#"{"dependencies": {"pg": "8"}, "devDependencies": {"sqlite3": "5"}}"#;
        assert_eq!(proposed(&[SQL, ("package.json", dev)]), Some("postgresql"));
        // Prose that mentions a database names no requirement.
        let prose = "[project]\ndescription = \"Talks to postgres\"\ndependencies = [\"mysqlclient>=2\"]\n";
        assert_eq!(proposed(&[SQL, ("pyproject.toml", prose)]), Some("mysql"));
        // sqlc's engine chooses the dialect.
        let sqlc = ("sqlc.yaml", "version: \"2\"\nsql:\n  - engine: sqlite\n    schema: schema.sql\n");
        assert_eq!(proposed(&[SQL, ("package.json", r#"{"dependencies": {"pg": "8"}}"#), sqlc]), None);
        let several = [
            SQL,
            ("package.json", r#"{"dependencies": {"pg": "8"}}"#),
            ("api/sqlc.yaml", sqlc.1),
            ("worker/sqlc.yaml", sqlc.1),
        ];
        assert_eq!(proposed(&several), Some("postgresql"));
        // One the extractor leaves out (a `tmp` copy) doesn't make a second.
        let scratch = [
            SQL,
            ("package.json", r#"{"dependencies": {"pg": "8"}}"#),
            sqlc,
            ("tmp/sqlc.yaml", sqlc.1),
        ];
        assert_eq!(proposed(&scratch), None);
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
