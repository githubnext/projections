//! Go and Gradle manifests, by the dependencies they declare: `go.mod`'s `require` directives, and Gradle's dependency
//! coordinates, outside comments, exclusions, the build's own tooling and other directives. Maven's coordinates are
//! matched here too.

use super::{OTHER, without_blocks, without_line_comments};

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

/// A Gradle build's dependency coordinates, outside comments, `exclude` clauses and the build's own tooling (its
/// `buildscript` block and `classpath` declarations): each quoted `group:artifact[:version]`, and
/// `group: '...', name: '...'` maps.
pub(super) fn gradle(text: &str) -> Vec<&'static str> {
    let text = without_buildscript(&without_line_comments(&without_blocks(text, "/*", "*/"), "//"));
    let quoted = |line: &str| -> Vec<String> { line.split(['"', '\'']).skip(1).step_by(2).map(str::to_owned).collect() };
    let mut found = Vec::new();
    // A declaration's inline exclusions follow it: only what comes before `exclude` on a line is declared.
    for line in text
        .lines()
        .map(|line| without_classpath(line.split("exclude").next().unwrap_or(line)))
    {
        let line = line.as_str();
        let strings = quoted(line);
        if let (Some(group), Some(name)) = (named(line, "group"), named(line, "name")) {
            found.extend(coordinate(&group, &name));
            continue;
        }
        for string in strings {
            let mut parts = string.split(':');
            if let (Some(group), Some(artifact)) = (parts.next(), parts.next()) {
                found.extend(coordinate(group, artifact));
            }
        }
    }
    found
}

/// The block of a Gradle build that configures the build itself, whose dependencies are its tooling.
const BUILDSCRIPT: &str = "buildscript";

/// The configuration of a build's own tooling.
const CLASSPATH: &str = "classpath";

/// Where the identifier `word` first is in `text`, a whole word.
fn word(text: &str, word: &str) -> Option<usize> {
    let identifier = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(word)
        .map(|(at, _)| at)
        .find(|&at| !text[..at].ends_with(identifier) && !text[at + word.len()..].starts_with(identifier))
}

/// A Gradle build without its `buildscript { … }` blocks, each to the brace that closes it outside quoted strings.
fn without_buildscript(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = word(rest, BUILDSCRIPT) {
        let block = rest[at + BUILDSCRIPT.len()..].trim_start();
        if !block.starts_with('{') {
            kept.push_str(&rest[..at + BUILDSCRIPT.len()]);
            rest = &rest[at + BUILDSCRIPT.len()..];
            continue;
        }
        kept.push_str(&rest[..at]);
        rest = &block[closing(block)..];
    }
    kept.push_str(rest);
    kept
}

/// A line of a Gradle build without its `classpath` declarations, each to the end of the coordinate it quotes.
fn without_classpath(line: &str) -> String {
    let mut kept = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = word(rest, CLASSPATH) {
        kept.push_str(&rest[..at]);
        let declared = &rest[at + CLASSPATH.len()..];
        let end = declared.find(['"', '\'']).and_then(|start| {
            let quote = declared[start..].chars().next()?;
            declared[start + 1..].find(quote).map(|end| start + end + 2)
        });
        rest = &declared[end.unwrap_or(declared.len())..];
    }
    kept.push_str(rest);
    kept
}

/// Where the block that `block` opens with `{` ends: after its closing brace outside quoted strings, or at its end.
fn closing(block: &str) -> usize {
    let mut depth = 0usize;
    let mut quote = None;
    for (at, character) in block.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), _) if open == character => quote = None,
            (None, '{') => depth += 1,
            (None, '}') if depth == 1 => return at + 1,
            (None, '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    block.len()
}

/// The quoted value of `key:` (or `key =`) on a Gradle `line`: `group: 'org.postgresql'`.
fn named(line: &str, key: &str) -> Option<String> {
    let at = line.find(&format!("{key}:")).or_else(|| line.find(&format!("{key} =")))?;
    let rest = &line[at + key.len() + 1..];
    let start = rest.find(['"', '\''])?;
    let quote = rest[start..].chars().next()?;
    let value = rest[start + 1..].split(quote).next()?;
    Some(value.to_owned())
}

#[cfg(test)]
mod tests;
