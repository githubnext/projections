//! Go modules and Maven coordinates: `go.mod`'s `require` directives, outside comments and other directives, and the
//! database drivers Maven and Gradle builds name by their coordinates.

use super::{OTHER, without_line_comments};

/// Go modules that are database drivers, by the start of their paths, and their families.
const GO_MODULES: &[(&str, &str)] = &[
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
];

/// Maven coordinates that are database drivers, each a group and an artifact exactly (a BOM such as
/// `org.postgresql:postgresql-bom` is no driver), and their families. Oracle's are matched by [`ORACLE_GROUPS`].
const COORDINATES: &[(&str, &str, &str)] = &[
    ("org.postgresql", "postgresql", "postgresql"),
    ("com.mysql", "mysql-connector-j", "mysql"),
    ("mysql", "mysql-connector-java", "mysql"),
    ("org.mariadb.jdbc", "mariadb-java-client", "mysql"),
    ("org.xerial", "sqlite-jdbc", "sqlite"),
    ("com.microsoft.sqlserver", "mssql-jdbc", "sqlserver"),
    ("com.h2database", "h2", OTHER),
    ("org.hsqldb", "hsqldb", OTHER),
    ("org.apache.derby", "derby", OTHER),
];

/// The groups of Oracle's JDBC driver, whose artifact is [`ORACLE_ARTIFACT`] and the Java version it targets
/// (`ojdbc11`).
const ORACLE_GROUPS: [&str; 2] = ["com.oracle.database.jdbc", "com.oracle.ojdbc"];

/// The start of Oracle's JDBC driver artifacts, which only digits follow.
const ORACLE_ARTIFACT: &str = "ojdbc";

/// The family of the Maven coordinate `group`:`artifact`.
pub(super) fn coordinate(group: &str, artifact: &str) -> Option<&'static str> {
    let (group, artifact) = (group.trim(), artifact.trim());
    let oracle = artifact
        .strip_prefix(ORACLE_ARTIFACT)
        .is_some_and(|version| !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit()));
    if oracle && ORACLE_GROUPS.contains(&group) {
        return Some("oracle");
    }
    COORDINATES
        .iter()
        .find(|(known, name, _)| *known == group && *name == artifact)
        .map(|(_, _, family)| *family)
}

/// `go.mod`'s required modules, in `require` directives and blocks (not `exclude`, `replace` or `retract`).
pub(super) fn go_mod(text: &str) -> Vec<&'static str> {
    let text = without_line_comments(text, "//");
    let mut found = Vec::new();
    let mut block: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        let module = match block {
            Some(_) if line.starts_with(')') => {
                block = None;
                continue;
            }
            Some(directive) => (directive == "require").then_some(line),
            None => {
                let (directive, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                if rest.trim() == "(" {
                    block = Some(directive);
                    continue;
                }
                (directive == "require").then_some(rest)
            }
        };
        let Some(path) = module.and_then(|module| module.split_whitespace().next()) else {
            continue;
        };
        found.extend(
            GO_MODULES
                .iter()
                .find(|(prefix, _)| path.starts_with(prefix))
                .map(|(_, family)| *family),
        );
    }
    found
}

#[cfg(test)]
mod tests;
