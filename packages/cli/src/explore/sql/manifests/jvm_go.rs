//! Go, Maven and Gradle manifests, by the dependencies they declare: `go.mod`'s `require` directives, and Maven's and
//! Gradle's dependency coordinates, outside comments, exclusions and other directives.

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

/// Maven coordinates that are database drivers: a group, the start of an artifact (empty for any), and the family.
const COORDINATES: &[(&str, &str, &str)] = &[
    ("org.postgresql", "postgresql", "postgresql"),
    ("com.mysql", "mysql-connector", "mysql"),
    ("mysql", "mysql-connector", "mysql"),
    ("org.mariadb.jdbc", "mariadb-java-client", "mysql"),
    ("org.xerial", "sqlite-jdbc", "sqlite"),
    ("com.microsoft.sqlserver", "mssql-jdbc", "sqlserver"),
    ("com.oracle.database.jdbc", "ojdbc", "oracle"),
    ("com.oracle.ojdbc", "ojdbc", "oracle"),
    ("com.h2database", "h2", OTHER),
    ("org.hsqldb", "hsqldb", OTHER),
    ("org.apache.derby", "", OTHER),
];

/// The family of the Maven coordinate `group`:`artifact`.
fn coordinate(group: &str, artifact: &str) -> Option<&'static str> {
    COORDINATES
        .iter()
        .find(|(known, prefix, _)| *known == group.trim() && artifact.trim().starts_with(prefix))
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

/// The text of the first `<name>` element in `xml`.
fn element<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find("</")?;
    Some(&xml[start..start + end])
}

/// A Maven POM's `<dependency>` coordinates, outside comments and `<exclusions>`.
pub(super) fn maven(text: &str) -> Vec<&'static str> {
    let text = without_blocks(&without_blocks(text, "<!--", "-->"), "<exclusions>", "</exclusions>");
    text.split("<dependency>")
        .skip(1)
        .filter_map(|dependency| {
            let dependency = &dependency[..dependency.find("</dependency>").unwrap_or(dependency.len())];
            coordinate(element(dependency, "groupId")?, element(dependency, "artifactId")?)
        })
        .collect()
}

/// A Gradle build's dependency coordinates, outside comments and `exclude` clauses: each quoted `group:artifact[:version]`,
/// and `group: '...', name: '...'` maps.
pub(super) fn gradle(text: &str) -> Vec<&'static str> {
    let text = without_line_comments(&without_blocks(text, "/*", "*/"), "//");
    let quoted = |line: &str| -> Vec<String> { line.split(['"', '\'']).skip(1).step_by(2).map(str::to_owned).collect() };
    let mut found = Vec::new();
    // A declaration's inline exclusions follow it: only what comes before `exclude` on a line is declared.
    for line in text.lines().map(|line| line.split("exclude").next().unwrap_or(line)) {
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
mod tests {
    use super::*;

    #[test]
    fn go_requirements_count_and_other_directives_dont() {
        let module = "module x\n\nrequire github.com/lib/pq v1.10.9\n\nrequire (\n\tgithub.com/jackc/pgx/v5 v5.5.0 // indirect\n)\n\nexclude github.com/go-sql-driver/mysql v1.0.0\n\nreplace (\n\tgithub.com/mattn/go-sqlite3 => ../sqlite\n)\n";
        assert_eq!(go_mod(module), ["postgresql", "postgresql"]);
    }

    #[test]
    fn maven_dependencies_count_and_exclusions_and_prose_dont() {
        let pom = "<project><description>Uses org.postgresql elsewhere</description><dependencies>\
            <dependency><groupId>com.mysql</groupId><artifactId>mysql-connector-j</artifactId>\
            <exclusions><exclusion><groupId>org.postgresql</groupId><artifactId>postgresql</artifactId></exclusion></exclusions>\
            </dependency></dependencies></project>";
        assert_eq!(maven(pom), ["mysql"]);
    }

    #[test]
    fn gradle_coordinates_count_and_exclusions_and_prose_dont() {
        let build = "description = 'Talks to org.postgresql someday'\n\
            dependencies {\n\
              runtimeOnly(\"com.mysql:mysql-connector-j:8.4.0\") {\n\
                exclude group: 'org.postgresql', module: 'postgresql'\n\
              }\n\
              implementation group: 'org.mariadb.jdbc', name: 'mariadb-java-client', version: '3'\n\
            }\n";
        assert_eq!(gradle(build), ["mysql", "mysql"]);
        let inline = "runtimeOnly('org.postgresql:postgresql:42.7.3') { exclude group: 'com.h2database', module: 'h2' }\n";
        assert_eq!(gradle(inline), ["postgresql"]);
    }
}
