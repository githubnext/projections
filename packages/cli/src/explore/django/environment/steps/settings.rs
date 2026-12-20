//! The settings a project holds that decide whether Poetry or Pipenv uses its existing `.venv`.

use super::REDIRECTS;
use std::path::Path;

/// Bytes a project's settings file (`poetry.toml`, `Pipfile`, `.env`) may hold for explore to read it.
const MAX_SETTINGS: u64 = 64 * 1024;

/// Whether the project in `directory` (repository-relative, in the repository at `root`) leaves `program` (Poetry or
/// Pipenv) using its existing `.venv`, by the settings it holds: Poetry's `poetry.toml` doesn't set
/// `virtualenvs.in-project` to false, and Pipenv's own setting ([`pipenv_in_project`]) isn't false. A settings file
/// explore can't read safely may say anything; a user's own configuration is outside the project, so explore can't
/// read it.
pub(in super::super) fn keeps_venv(program: &str, root: &Path, directory: &str) -> bool {
    match program {
        "poetry" => {
            matches!(setting(root, directory, "poetry.toml", "virtualenvs", "in-project"), Some(Ok(value)) if value.as_ref().and_then(toml::Value::as_bool) != Some(false))
        }
        "pipenv" => matches!(pipenv_in_project(root, directory), Some(None | Some(true))),
        _ => false,
    }
}

/// Whether the Pipenv project in `directory` says itself to use its `.venv`. Without that, Pipenv uses an existing
/// `.venv` unless it already made an environment for the directory in its `WORKON_HOME`, which explore can't see.
pub(in super::super) fn explicit_pipenv(root: &Path, directory: &str) -> bool {
    pipenv_in_project(root, directory) == Some(Some(true))
}

/// Pipenv's in-project setting for the project in `directory`, in Pipenv's order: `PIPENV_VENV_IN_PROJECT`, then
/// `PIPENV_NO_VENV_IN_PROJECT`, from the `.env` it loads, then the `Pipfile`'s `[pipenv] venv_in_project`. `Some(None)`
/// when none sets it; None when explore can't tell (a file it can't read safely, a `.env` setting another variable that
/// moves Pipenv's environment or one with `${...}` Pipenv expands, or a `.env` that opts in where the `Pipfile` opts
/// out). A `.env` may be local, missing from the revisions a sweep reads, so its opting in is never relied on.
fn pipenv_in_project(root: &Path, directory: &str) -> Option<Option<bool>> {
    let dotenv = settings(root, directory, ".env")?;
    let mut assigned = std::collections::BTreeMap::new();
    for (name, value) in dotenv.lines().filter_map(assignment) {
        let name = name.to_ascii_uppercase();
        if REDIRECTS.contains(&name.as_str()) {
            assigned.insert(name, value);
        }
    }
    let yes = assigned.remove("PIPENV_VENV_IN_PROJECT");
    let no = assigned.remove("PIPENV_NO_VENV_IN_PROJECT");
    if !assigned.is_empty() || yes.or(no).is_some_and(|value| value.contains('$')) {
        return None;
    }
    // The first one set decides, as a boolean; a value that isn't one leaves it to the `Pipfile`.
    let dotenv = match (yes, no) {
        (Some(yes), _) => boolean(yes),
        (None, Some(no)) => boolean(no).map(|no| !no),
        (None, None) => None,
    };
    if dotenv == Some(false) {
        return Some(Some(false));
    }
    let pipfile = setting(root, directory, "Pipfile", "pipenv", "venv_in_project")?.ok()?;
    match (dotenv, pipfile.as_ref().map(truthy)) {
        (Some(true), Some(false)) => None,
        (_, pipfile) => Some(pipfile),
    }
}

/// A project's settings file `name` in `directory`: empty when there's none, None when explore can't read it safely.
fn settings(root: &Path, directory: &str, name: &str) -> Option<String> {
    let relative = Path::new(directory).join(name);
    match root.join(&relative).symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        _ => crate::explore::files::whole(root, &relative.to_string_lossy(), MAX_SETTINGS),
    }
}

/// The value of `key` in `table` of the TOML settings file `name`: None when explore can't read it, an error when it
/// doesn't parse.
fn setting(root: &Path, directory: &str, name: &str, table: &str, key: &str) -> Option<Result<Option<toml::Value>, toml::de::Error>> {
    settings(root, directory, name).map(|text| {
        text.parse::<toml::Table>()
            .map(|settings| settings.get(table).and_then(|table| table.get(key)).cloned())
    })
}

/// Whether Python reads a TOML value as true, as Pipenv reads `venv_in_project`.
fn truthy(value: &toml::Value) -> bool {
    match value {
        toml::Value::Boolean(value) => *value,
        toml::Value::Integer(value) => *value != 0,
        toml::Value::Float(value) => *value != 0.0,
        toml::Value::String(value) => !value.is_empty(),
        toml::Value::Array(value) => !value.is_empty(),
        toml::Value::Table(value) => !value.is_empty(),
        toml::Value::Datetime(_) => true,
    }
}

/// A variable's value as Pipenv reads it as a boolean; None for any other value.
fn boolean(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// The name and value a dotenv line assigns, as Pipenv's dotenv reads them: after an optional `export`, a name (bare or
/// single-quoted), `=`, and a value, quoted or bare up to an inline comment (` #`). None for a comment or a line that
/// assigns nothing.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let line = match line.strip_prefix("export") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => line,
    };
    if line.starts_with('#') {
        return None;
    }
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    let name = name.strip_prefix('\'').and_then(|name| name.strip_suffix('\'')).unwrap_or(name);
    let value = value.trim_start();
    let value = match value.chars().next() {
        Some(quote @ ('"' | '\'')) => value[1..].split(quote).next()?,
        _ => {
            let comment = value
                .char_indices()
                .find(|(at, character)| *character == '#' && value[..*at].ends_with(char::is_whitespace))
                .map_or(value.len(), |(at, _)| at);
            value[..comment].trim_end()
        }
    };
    Some((name, value))
}
