//! Python manifests: requirements files, `pyproject.toml` (PEP 621 and Poetry) and Pipfiles, by the distributions
//! they require, named as PyPI normalizes them (PEP 503).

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

/// Words that mark a requirements file as something other than the application's runtime requirements: a file whose
/// name (`requirements-dev.txt`), or a directory between it and its `requirements` directory (`requirements/test/…`),
/// has one of them among its `-`, `_` and `.`-separated words doesn't count. Names alone don't say how a file is used;
/// these are the conventional ones for development, test, CI, documentation, lint and type-checking requirements,
/// constraints and local overrides.
const NOT_RUNTIME: &[&str] = &[
    "dev",
    "develop",
    "development",
    "test",
    "tests",
    "testing",
    "ci",
    "docs",
    "doc",
    "lint",
    "typing",
    "types",
    "constraints",
    "local",
];

/// The name of a requirements file's stem, or of the directory that holds requirements files.
const REQUIREMENTS: &str = "requirements";

/// Whether `path` (lower case) is a requirements file the application runs with: a `requirements*.txt`, or a `.txt`
/// under a `requirements` directory, that neither its name nor a directory between it and that directory marks as
/// not the application's runtime ([`NOT_RUNTIME`]).
pub(super) fn runtime_requirements(path: &str) -> bool {
    let mut segments = path.rsplit('/');
    let Some(stem) = segments.next().and_then(|name| name.strip_suffix(".txt")) else {
        return false;
    };
    let directories: Vec<&str> = segments.collect();
    let between = directories.iter().position(|directory| *directory == REQUIREMENTS);
    if between.is_none() && !stem.starts_with(REQUIREMENTS) {
        return false;
    }
    let between = &directories[..between.unwrap_or(0)];
    !std::iter::once(&stem)
        .chain(between)
        .any(|name| name.split(['-', '_', '.']).any(|word| NOT_RUNTIME.contains(&word)))
}

/// `name` as PyPI normalizes it: lower case, each run of `-`, `_` and `.` one `-`.
fn normalized(name: &str) -> String {
    let mut normal = String::with_capacity(name.len());
    for character in name.chars() {
        if !matches!(character, '-' | '_' | '.') {
            normal.push(character.to_ascii_lowercase());
        } else if !normal.ends_with('-') {
            normal.push('-');
        }
    }
    normal
}

/// The family of a Python requirement (`psycopg[binary]>=3; python_version > "3.8"`), when it names a distribution:
/// a name, then nothing, whitespace, extras, a version (or `(`, PEP 508's parenthesized one), markers, a list's next one
/// or a direct reference (`@`). Options
/// (`-r base.txt`), URLs and paths (`psycopg/`) name none.
fn requirement(text: &str) -> Option<&'static str> {
    let text = text.trim();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .unwrap_or(text.len());
    let (name, after) = text.split_at(end);
    let starts = name.starts_with(|c: char| c.is_ascii_alphanumeric());
    let ends = after
        .chars()
        .next()
        .is_none_or(|c| c.is_whitespace() || matches!(c, '[' | '(' | '<' | '>' | '=' | '!' | '~' | ';' | ',' | '@'));
    if !(starts && ends) {
        return None;
    }
    let name = normalized(name);
    PYPI.iter().find(|(known, _)| *known == name).map(|(_, family)| *family)
}

/// A requirements file's requirements, each line's up to its comment.
pub(super) fn requirements(text: &str) -> Vec<&'static str> {
    text.lines()
        .filter_map(|line| requirement(line.split('#').next().unwrap_or("")))
        .collect()
}

/// `pyproject.toml`'s dependencies: PEP 621's `project.dependencies` and Poetry's `tool.poetry.dependencies`, less
/// the optional ones (not optional, development or test groups).
pub(super) fn pyproject(text: &str) -> Vec<&'static str> {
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
        .flatten()
        .filter(|(_, specification)| !optional(specification))
        .filter_map(|(name, _)| requirement(name));
    listed.chain(poetry).collect()
}

/// Whether a Poetry dependency's `specification` is optional (`{ version = "^3", optional = true }`), in each of its
/// constraints when it has several.
fn optional(specification: &toml::Value) -> bool {
    let marked = |table: &toml::Value| table.get("optional").and_then(toml::Value::as_bool) == Some(true);
    match specification.as_array() {
        Some(constraints) => !constraints.is_empty() && constraints.iter().all(marked),
        None => marked(specification),
    }
}

/// A Pipfile's `[packages]` (not its `[dev-packages]`).
pub(super) fn pipfile(text: &str) -> Vec<&'static str> {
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

#[cfg(test)]
mod tests;
