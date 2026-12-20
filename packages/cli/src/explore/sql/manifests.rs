//! The database families an application's manifests name, each manifest read by its own format and outside its
//! comments: npm's `dependencies`, a Gemfile's `gem` lines, Python's runtime requirements and `pyproject.toml` or
//! Pipfile dependency fields, Go modules, Maven's direct dependencies and Gradle's coordinates, .NET
//! `PackageReference`s and a Prisma datasource's `provider`.

use serde_json::Value;

mod dotnet;
mod gradle;
mod jvm_go;
mod maven;
mod python;
mod xml;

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

/// Prisma's datasource providers and their families.
const PRISMA_PROVIDERS: &[(&str, &str)] = &[
    ("postgresql", "postgresql"),
    ("postgres", "postgresql"),
    ("mysql", "mysql"),
    ("sqlite", "sqlite"),
    ("sqlserver", "sqlserver"),
    ("cockroachdb", OTHER),
];

/// The families a manifest's text names.
type Reader = fn(&str) -> Vec<&'static str>;

/// The byte order mark an editor may write at the start of UTF-8 text.
const BYTE_ORDER_MARK: char = '\u{feff}';

/// How `file` names its database, when it is a manifest this reads: the families its text names, read past a UTF-8
/// byte order mark.
pub(super) fn reader(file: &str) -> Option<impl Fn(&str) -> Vec<&'static str>> {
    let read = format(file)?;
    Some(move |text: &str| read(text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text)))
}

/// The reader of `file`'s format, when it is a manifest this reads. Central package versions
/// (`Directory.Packages.props`) pin packages without referencing them, so they aren't read.
fn format(file: &str) -> Option<Reader> {
    let path = file.to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    match name {
        "package.json" => Some(npm),
        "gemfile" => Some(gems),
        "pyproject.toml" => Some(python::pyproject),
        "pipfile" => Some(python::pipfile),
        "go.mod" => Some(jvm_go::go_mod),
        "pom.xml" => Some(maven::maven),
        "build.gradle" | "build.gradle.kts" => Some(gradle::gradle),
        _ if name.ends_with(".prisma") => Some(prisma),
        _ if python::runtime_requirements(&path) => Some(python::requirements),
        _ if name.ends_with(".csproj") || name.ends_with(".fsproj") || name.ends_with(".vbproj") => Some(dotnet::dotnet),
        _ => None,
    }
}

/// The family `table` gives the package `name`.
fn family(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(known, _)| *known == name).map(|(_, family)| *family)
}

/// `text` without the spans from each `open` to its `close` (XML's and block comments).
pub(super) fn without_blocks(text: &str, open: &str, close: &str) -> String {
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
pub(super) fn without_line_comments(text: &str, marker: &str) -> String {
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
    let Ok(manifest) = serde_json::from_str::<Value>(text) else {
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
mod tests;
