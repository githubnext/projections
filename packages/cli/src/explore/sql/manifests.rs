//! The database families an application's manifests name, each manifest read by its own format and outside its
//! comments: npm's `dependencies`, a Gemfile's `gem` lines, Python's requirements and `pyproject.toml` or Pipfile
//! dependency fields, Go, Maven and Gradle coordinates, .NET `PackageReference`s and a Prisma datasource's `provider`.

use serde_json::Value;

/// A database family a manifest names: one of `sql-schema`'s dialects (`inputs.dialect`), or a database it doesn't
/// read (H2, CockroachDB), which makes the families ambiguous all the same.
pub(super) const OTHER: &str = "other";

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

/// Text in a Go, Maven or Gradle manifest, outside its comments, that names a driver, and its family.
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

/// NuGet packages that are database drivers or EF Core providers, by the start of their IDs, and their families.
const NUGET: &[(&str, &str)] = &[
    ("Npgsql", "postgresql"),
    ("Pomelo.EntityFrameworkCore.MySql", "mysql"),
    ("MySqlConnector", "mysql"),
    ("MySql.Data", "mysql"),
    ("MySql.EntityFrameworkCore", "mysql"),
    ("Microsoft.EntityFrameworkCore.SqlServer", "sqlserver"),
    ("Microsoft.Data.SqlClient", "sqlserver"),
    ("System.Data.SqlClient", "sqlserver"),
    ("Microsoft.EntityFrameworkCore.Sqlite", "sqlite"),
    ("Microsoft.Data.Sqlite", "sqlite"),
    ("Oracle.ManagedDataAccess", "oracle"),
    ("Oracle.EntityFrameworkCore", "oracle"),
];

/// The families a manifest's text names.
pub(super) type Reader = fn(&str) -> Vec<&'static str>;

/// How `file` names its database, when it is a manifest this reads. Central package versions
/// (`Directory.Packages.props`) pin packages without referencing them, so they aren't read.
pub(super) fn reader(file: &str) -> Option<Reader> {
    let lower = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    match lower.as_str() {
        "package.json" => Some(npm),
        "gemfile" => Some(gems),
        "pyproject.toml" => Some(pyproject),
        "pipfile" => Some(pipfile),
        "go.mod" => Some(|text| drivers(&without_line_comments(text, "//"))),
        "pom.xml" => Some(|text| drivers(&without_blocks(text, "<!--", "-->"))),
        "build.gradle" | "build.gradle.kts" => Some(|text| drivers(&without_line_comments(&without_blocks(text, "/*", "*/"), "//"))),
        _ if lower.ends_with(".prisma") => Some(prisma),
        _ if lower.starts_with("requirements") && lower.ends_with(".txt") => Some(requirements),
        _ if lower.ends_with(".csproj") || lower.ends_with(".fsproj") || lower.ends_with(".vbproj") => Some(dotnet),
        _ => None,
    }
}

/// The family `table` gives the package `name`.
fn family(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(known, _)| *known == name).map(|(_, family)| *family)
}

/// `text` without the spans from each `open` to its `close` (XML's and block comments).
fn without_blocks(text: &str, open: &str, close: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(open) {
        kept.push_str(&rest[..start]);
        rest = rest[start + open.len()..]
            .find(close)
            .map_or("", |end| &rest[start + open.len() + end + close.len()..]);
    }
    kept.push_str(rest);
    kept
}

/// `text` with each line cut at `marker` outside a double-quoted string (`//` in Go, Gradle and Prisma).
fn without_line_comments(text: &str, marker: &str) -> String {
    text.lines().map(|line| cut(line, marker)).collect::<Vec<_>>().join("\n")
}

/// `line` up to `marker`, where it isn't in a double-quoted string.
fn cut<'a>(line: &'a str, marker: &str) -> &'a str {
    let mut quoted = false;
    for (at, character) in line.char_indices() {
        if character == '"' {
            quoted = !quoted;
        } else if !quoted && line[at..].starts_with(marker) {
            return &line[..at];
        }
    }
    line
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

/// A Gemfile's `gem "name"` lines (a commented-out one starts with `#`).
fn gems(text: &str) -> Vec<&'static str> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("gem")?.trim_start();
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            family(GEMS, rest[1..].split(quote).next()?)
        })
        .collect()
}

/// The family of a Python requirement (`psycopg[binary]>=3; python_version > "3.8"`), by its name normalized as PyPI
/// normalizes it.
fn requirement(text: &str) -> Option<&'static str> {
    let text = text.trim();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .unwrap_or(text.len());
    family(PYPI, &text[..end].to_ascii_lowercase().replace(['_', '.'], "-"))
}

/// A requirements file's requirements, each line's up to its comment.
fn requirements(text: &str) -> Vec<&'static str> {
    text.lines()
        .filter_map(|line| requirement(line.split('#').next().unwrap_or("")))
        .collect()
}

/// `pyproject.toml`'s dependencies: PEP 621's `project.dependencies` and Poetry's `tool.poetry.dependencies` (not
/// optional, development or test groups).
fn pyproject(text: &str) -> Vec<&'static str> {
    let Ok(manifest) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let listed = manifest
        .get("project")
        .and_then(|project| project.get("dependencies"))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .filter_map(requirement);
    let poetry = manifest
        .get("tool")
        .and_then(|tool| tool.get("poetry"))
        .and_then(|poetry| poetry.get("dependencies"))
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|dependencies| dependencies.keys())
        .filter_map(|name| requirement(name));
    listed.chain(poetry).collect()
}

/// A Pipfile's `[packages]` (not its `[dev-packages]`).
fn pipfile(text: &str) -> Vec<&'static str> {
    let Ok(manifest) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    manifest
        .get("packages")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|packages| packages.keys())
        .filter_map(|name| requirement(name))
        .collect()
}

/// The drivers a Go, Maven or Gradle manifest names, its comments removed, by the text that names each.
fn drivers(text: &str) -> Vec<&'static str> {
    DRIVERS
        .iter()
        .filter(|(names, _)| text.contains(names))
        .map(|(_, family)| *family)
        .collect()
}

/// A .NET project's `PackageReference`s outside its comments, by the start of each `Include`, in either quote.
fn dotnet(text: &str) -> Vec<&'static str> {
    let text = without_blocks(text, "<!--", "-->");
    text.split("<PackageReference")
        .skip(1)
        .filter_map(|element| {
            let element = &element[..element.find('>').unwrap_or(element.len())];
            let value = element.split("Include").nth(1)?.trim_start().strip_prefix('=')?.trim_start();
            let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let id = value[1..].split(quote).next()?;
            NUGET.iter().find(|(prefix, _)| id.starts_with(prefix)).map(|(_, family)| *family)
        })
        .collect()
}

/// A Prisma schema's datasources' `provider`s, its `//` comments removed.
fn prisma(text: &str) -> Vec<&'static str> {
    let text = without_line_comments(text, "//");
    let mut found = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("datasource") && line.ends_with('{') {
            inside = true;
        } else if inside && line.starts_with('}') {
            inside = false;
        } else if inside && let Some(value) = line.strip_prefix("provider").and_then(|rest| rest.trim_start().strip_prefix('=')) {
            let value = value.trim().trim_matches('"');
            found.extend(PRISMA_PROVIDERS.iter().find(|(name, _)| *name == value).map(|(_, family)| *family));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str, text: &str) -> Vec<&'static str> {
        reader(file).map(|read| read(text)).unwrap_or_default()
    }

    #[test]
    fn dotnet_references_are_read_in_either_quote_and_outside_comments() {
        let project = "<Project>\n  <!-- <PackageReference Include=\"Npgsql\" /> -->\n  <PackageReference Include='MySqlConnector' Version='2' />\n</Project>";
        assert_eq!(read("Api/Api.csproj", project), ["mysql"]);
        assert_eq!(
            read("Directory.Packages.props", "<PackageVersion Include=\"Npgsql\" Version=\"8\" />"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn python_dependencies_are_read_from_their_fields() {
        let project = "[project]\ndescription = \"psycopg integration example\"\ndependencies = []\n";
        assert_eq!(read("pyproject.toml", project), Vec::<&str>::new());
        assert_eq!(
            read("pyproject.toml", "[project]\ndependencies = ['psycopg[binary]>=3']\n"),
            ["postgresql"]
        );
        let poetry = "[tool.poetry.dependencies]\npython = \"^3.12\"\nmysqlclient = \"^2\"\n[tool.poetry.group.dev.dependencies]\naiosqlite = \"*\"\n";
        assert_eq!(read("pyproject.toml", poetry), ["mysql"]);
        assert_eq!(
            read("Pipfile", "[packages]\nasyncpg = \"*\"\n[dev-packages]\naiosqlite = \"*\"\n"),
            ["postgresql"]
        );
        assert_eq!(read("requirements.txt", "# psycopg2\nmysqlclient==2.2  # the driver\n"), ["mysql"]);
    }

    #[test]
    fn comments_name_no_dependency() {
        assert_eq!(
            read(
                "go.mod",
                "require (\n\t// github.com/lib/pq v1\n\tgithub.com/go-sql-driver/mysql v1.8.0\n)\n"
            ),
            ["mysql"]
        );
        assert_eq!(
            read(
                "pom.xml",
                "<!-- <groupId>org.postgresql</groupId> --><groupId>org.mariadb.jdbc</groupId>"
            ),
            ["mysql"]
        );
        let gradle = "repositories { maven { url \"https://repo.example\" } }\n// implementation 'org.postgresql:postgresql'\n/* runtimeOnly 'com.h2database:h2' */\nruntimeOnly 'com.mysql:mysql-connector-j'\n";
        assert_eq!(read("build.gradle", gradle), ["mysql"]);
        assert_eq!(read("Gemfile", "# gem 'pg'\ngem 'mysql2'\n"), ["mysql"]);
    }

    #[test]
    fn prisma_providers_are_read_past_comments() {
        let schema = "// datasource old { }\ngenerator client {\n  provider = \"prisma-client-js\"\n}\ndatasource db {\n  provider = \"mysql\" // production\n  url = env(\"URL\")\n}\n";
        assert_eq!(read("prisma/schema.prisma", schema), ["mysql"]);
    }
}
