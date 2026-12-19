//! The project's `.venv` that Poetry or Pipenv installs into when an earlier step created it: each uses a `.venv` beside
//! its project's manifest unless a setting says otherwise (Poetry's `virtualenvs.in-project`, Pipenv's
//! `PIPENV_VENV_IN_PROJECT`).

use super::REDIRECTS;
use super::redirects::has_option;
use super::{program, tidy};
use crate::environment::Step;
use crate::explore::typescript::prepare::shell::command;
use std::path::Path;

/// `.venv`, when `program` (Poetry or Pipenv, with `arguments`) installs into it: the step's directory in the repository
/// at `root` holds the project's manifest and leaves the tool's environment where it is ([`keeps_venv`]), and an earlier
/// step in that directory created `.venv` there. None when an option moves the project or installs outside an
/// environment.
pub(super) fn existing(program: &str, arguments: &[String], step: &Step, earlier: &[Step], root: &Path) -> Option<String> {
    let directory = root.join(&step.directory);
    let manifest = match program {
        "poetry" if !has_option(arguments, &["--directory", "-C", "--project", "-P"]) => "pyproject.toml",
        "pipenv" if !arguments.iter().any(|word| word == "--system") => "Pipfile",
        _ => return None,
    };
    if !directory.join(manifest).is_file() || !keeps_venv(program, root, &step.directory) {
        return None;
    }
    earlier
        .iter()
        .any(|before| creates_venv(before, &step.directory))
        .then(|| ".venv".to_owned())
}

/// Bytes a project's settings file (`poetry.toml`, `.env`) may hold for explore to read it.
const MAX_SETTINGS: u64 = 64 * 1024;

/// The options of `python -m venv` that still create an environment with pip in it, and whether each takes a value.
const VENV_OPTIONS: [(&str, bool); 8] = [
    ("--system-site-packages", false),
    ("--symlinks", false),
    ("--copies", false),
    ("--clear", false),
    ("--upgrade", false),
    ("--upgrade-deps", false),
    ("--without-scm-ignore-files", false),
    ("--prompt", true),
];

/// Whether the project in `directory` (repository-relative, in the repository at `root`) leaves `program` (Poetry or
/// Pipenv) using its existing `.venv`, by the settings it holds: Poetry's `poetry.toml` doesn't set
/// `virtualenvs.in-project` to false, and the `.env` Pipenv loads sets no variable that moves its environment. A
/// settings file explore can't read safely may say anything; a user's own configuration is outside the project, so
/// explore can't read it.
pub(in super::super) fn keeps_venv(program: &str, root: &Path, directory: &str) -> bool {
    let settings = |name: &str| {
        let relative = Path::new(directory).join(name);
        match root.join(&relative).symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
            _ => crate::explore::files::whole(root, &relative.to_string_lossy(), MAX_SETTINGS),
        }
    };
    match program {
        "poetry" => settings("poetry.toml").is_some_and(|text| {
            text.parse::<toml::Table>().is_ok_and(|settings| {
                settings
                    .get("virtualenvs")
                    .and_then(|virtualenvs| virtualenvs.get("in-project"))
                    .and_then(toml::Value::as_bool)
                    != Some(false)
            })
        }),
        "pipenv" => settings(".env").is_some_and(|text| text.lines().all(keeps_pipenv_venv)),
        _ => false,
    }
}

/// Whether a line of a dotenv file leaves Pipenv's environment in the project's `.venv`: it assigns no variable that
/// moves it, unless it sets `PIPENV_VENV_IN_PROJECT` to a value Pipenv reads as true.
fn keeps_pipenv_venv(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line);
    let Some((name, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
        return true;
    };
    let name = name.trim().to_ascii_uppercase();
    if !REDIRECTS.contains(&name.as_str()) {
        return true;
    }
    let value = value.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
    name == "PIPENV_VENV_IN_PROJECT" && ["1", "true", "yes", "on"].contains(&value.as_str())
}

/// Whether a step creates `.venv` in `directory` (repository-relative) with `python -m venv`, read from its argument list.
pub(in super::super) fn creates_venv(step: &Step, directory: &str) -> bool {
    tidy(&step.directory) == tidy(directory) && command(&step.run).and_then(created).is_some_and(|name| tidy(&name) == ".venv")
}

/// The directory `python -m venv` creates, read from its argument list: `-m venv` first, or after the `py` launcher's
/// version (`py -3`), with only [`VENV_OPTIONS`]; None for another command, or one that creates several or none.
fn created(command: &[String]) -> Option<String> {
    let (program, arguments) = program(command)?;
    if !(program == "py" || program.starts_with("python")) {
        return None;
    }
    let version = |word: &String| {
        word.strip_prefix('-')
            .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
    };
    let arguments = match arguments.split_first() {
        Some((first, rest)) if program == "py" && version(first) => rest,
        _ => arguments,
    };
    let [m, venv, rest @ ..] = arguments else {
        return None;
    };
    if m != "-m" || venv != "venv" {
        return None;
    }
    let mut directories = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if !word.starts_with('-') {
            directories.push(word);
            continue;
        }
        // Help, `--without-pip` or an option it doesn't know may create nothing pip can install into.
        let (_, value) = VENV_OPTIONS.iter().find(|(option, _)| option == word)?;
        if *value {
            words.next()?;
        }
    }
    match directories.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}
