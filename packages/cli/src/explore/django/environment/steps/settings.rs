//! The settings a project holds that decide whether Poetry or Pipenv uses its existing `.venv`.

use super::REDIRECTS;
use std::path::Path;

/// Bytes a project's settings file (`poetry.toml`, `Pipfile`, `.env`) may hold for explore to read it.
const MAX_SETTINGS: u64 = 64 * 1024;

/// Whether the project in `directory` (repository-relative, in the repository at `root`) leaves `program` (Poetry or
/// Pipenv) using its existing `.venv`, by the settings it holds: Poetry's `poetry.toml` doesn't set
/// `virtualenvs.in-project` to false, and neither the `Pipfile`'s `[pipenv] venv_in_project` nor the `.env` Pipenv
/// loads moves Pipenv's environment. A settings file explore can't read safely may say anything; a user's own
/// configuration is outside the project, so explore can't read it.
pub(in super::super) fn keeps_venv(program: &str, root: &Path, directory: &str) -> bool {
    let settings = |name: &str| {
        let relative = Path::new(directory).join(name);
        match root.join(&relative).symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
            _ => crate::explore::files::whole(root, &relative.to_string_lossy(), MAX_SETTINGS),
        }
    };
    let setting = |name: &str, table: &str, key: &str| {
        settings(name).map(|text| {
            text.parse::<toml::Table>()
                .map(|settings| settings.get(table).and_then(|table| table.get(key)).cloned())
        })
    };
    match program {
        "poetry" => {
            matches!(setting("poetry.toml", "virtualenvs", "in-project"), Some(Ok(value)) if value.as_ref().and_then(toml::Value::as_bool) != Some(false))
        }
        "pipenv" => {
            matches!(setting("Pipfile", "pipenv", "venv_in_project"), Some(Ok(value)) if value.as_ref().is_none_or(truthy))
                && settings(".env").is_some_and(|text| text.lines().all(keeps_pipenv_venv))
        }
        _ => false,
    }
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

/// Whether a line of a dotenv file leaves Pipenv's environment in the project's `.venv`: it assigns no variable that
/// moves it, unless it sets `PIPENV_VENV_IN_PROJECT` to a value Pipenv reads as true.
fn keeps_pipenv_venv(line: &str) -> bool {
    let Some((name, value)) = assignment(line) else {
        return true;
    };
    let name = name.to_ascii_uppercase();
    if !REDIRECTS.contains(&name.as_str()) {
        return true;
    }
    name == "PIPENV_VENV_IN_PROJECT" && ["1", "true", "yes", "on"].contains(&value.to_ascii_lowercase().as_str())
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
