//! Reylo Migrate's order: its migrations as `reylo migrate` runs them, in the order the `reylo.lock` beside their
//! directory lists them.

use super::{Migration, Ordered, file_name};
use crate::constants::{REYLO_LOCK_VERSION, REYLO_TIMESTAMP_DIGITS};
use anyhow::{Result, bail};
use projections_extractor_sdk::parse_yaml;
use serde_json::Value;

/// Reylo Migrate's lock, beside its migrations directory: the migrations in the order they run.
pub const REYLO_LOCK: &str = "reylo.lock";

/// The migration `reylo migrate init` writes, which runs before every other.
const REYLO_INIT: &str = "init.sql";

/// Whether a directory's files, with the lock beside it, are a Reylo Migrate project's: its [`REYLO_LOCK`] is among
/// them, and every `.sql` file is named as a Reylo migration, as `reylo migrate` refuses a directory holding any other.
pub(crate) fn project<'p>(paths: impl Iterator<Item = &'p str> + Clone) -> bool {
    let names = paths.map(file_name);
    names.clone().any(|name| name == REYLO_LOCK) && names.filter(|name| name.ends_with(".sql")).all(migration)
}

/// Whether a file is named as a Reylo migration: `init.sql`, or `<yyyymmddhhmmss>_<name>.sql`.
fn migration(name: &str) -> bool {
    name == REYLO_INIT || reylo_version(name).is_some()
}

/// Reylo Migrate's migrations, as `reylo migrate` runs them: those its lock lists in its order, then those it doesn't
/// list yet, `init.sql` first and the others by name. Without a lock, all of them that second way.
pub(super) fn order(files: &[(String, String)]) -> Result<Ordered> {
    let mut ordered = Ordered::default();
    let mut lock: Option<(&str, Vec<String>)> = None;
    let mut found: Vec<Migration> = Vec::new();
    for (path, text) in files {
        let name = file_name(path);
        if name == REYLO_LOCK {
            lock = Some((path, reylo_lock(text, path)?));
        } else if migration(name) {
            found.push(Migration {
                path: path.clone(),
                version: reylo_version(name).map(str::to_owned),
                sql: text.clone(),
            });
        } else if name.ends_with(".sql") {
            ordered.ignored.push((
                path.clone(),
                "not named as a Reylo migration (init.sql or <yyyymmddhhmmss>_<name>.sql)".into(),
            ));
        }
    }
    found.sort_by(|a, b| name_order(a).cmp(&name_order(b)));
    let (lock, listed) = lock.unwrap_or_default();
    for name in listed {
        match found.iter().position(|m| file_name(&m.path) == name) {
            Some(at) => ordered.migrations.push(found.remove(at)),
            None => ordered
                .ignored
                .push((lock.to_owned(), format!("lists {name}, which the directory doesn't have"))),
        }
    }
    ordered.migrations.extend(found);
    Ok(ordered)
}

/// Where a migration falls when the lock doesn't list it: `init.sql`, which holds the schema the project started from,
/// first, then the others by name, which starts with the time each was written.
fn name_order(migration: &Migration) -> (bool, &str) {
    let name = file_name(&migration.path);
    (name != REYLO_INIT, name)
}

/// The timestamp of a Reylo migration's name: `20240101120000` of `20240101120000_create_users.sql`.
fn reylo_version(name: &str) -> Option<&str> {
    let (version, rest) = name.split_at_checked(REYLO_TIMESTAMP_DIGITS)?;
    let words = rest.strip_prefix('_')?.strip_suffix(".sql")?;
    let named = !words.is_empty() && words.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    (version.chars().all(|c| c.is_ascii_digit()) && named).then_some(version)
}

/// The migrations a Reylo lock lists, in order: each its `name` (with its `checksum`), or, as locks were written up to
/// Reylo 0.8.2, one string of the two.
fn reylo_lock(text: &str, path: &str) -> Result<Vec<String>> {
    let lock = parse_yaml(text, path)?;
    let version = match &lock["version"] {
        Value::Null => "1".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if !version
        .parse::<u64>()
        .is_ok_and(|version| (1..=REYLO_LOCK_VERSION).contains(&version))
    {
        bail!(
            "{path} is a version {version} lock, which Projections doesn't read (it reads 1 to {REYLO_LOCK_VERSION}); set inputs.schema to read the schema file instead"
        );
    }
    let entries = match &lock["migrations"] {
        Value::Null => return Ok(vec![]),
        Value::Array(entries) => entries,
        _ => bail!("{path}'s migrations aren't a list"),
    };
    entries
        .iter()
        .map(|entry| {
            let name = match entry {
                Value::Object(fields) => fields.get("name").and_then(Value::as_str),
                Value::String(line) => line.split_whitespace().next(),
                _ => None,
            };
            name.map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("{path} lists a migration without its name: {entry}"))
        })
        .collect()
}
