//! The project's `.venv` that Poetry or Pipenv installs into when an earlier step created it: each uses a `.venv` beside
//! its project's manifest unless a setting says otherwise (Poetry's `virtualenvs.in-project`, Pipenv's
//! `PIPENV_VENV_IN_PROJECT`).

use super::redirects::{has_option, names_redirect};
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
    if !directory.join(manifest).is_file() || !keeps_venv(program, &directory) {
        return None;
    }
    earlier
        .iter()
        .any(|before| creates_venv(before, &step.directory))
        .then(|| ".venv".to_owned())
}

/// Whether the project in `directory` leaves `program` (Poetry or Pipenv) using its existing `.venv`, by the settings
/// it holds: Poetry's `poetry.toml` doesn't set `virtualenvs.in-project` to false, and Pipenv's `.env`, which it loads,
/// names no variable that moves its environment. A user's own configuration is outside the project, so explore can't
/// read it.
pub(in super::super) fn keeps_venv(program: &str, directory: &Path) -> bool {
    match program {
        "poetry" => match std::fs::read_to_string(directory.join("poetry.toml")) {
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            Ok(text) => text.parse::<toml::Table>().is_ok_and(|settings| {
                settings
                    .get("virtualenvs")
                    .and_then(|virtualenvs| virtualenvs.get("in-project"))
                    .and_then(toml::Value::as_bool)
                    != Some(false)
            }),
        },
        "pipenv" => match std::fs::read_to_string(directory.join(".env")) {
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            Ok(text) => !text.split_whitespace().any(names_redirect),
        },
        _ => false,
    }
}

/// Whether a step creates `.venv` in `directory` (repository-relative) with `python -m venv`, read from its argument list.
pub(in super::super) fn creates_venv(step: &Step, directory: &str) -> bool {
    tidy(&step.directory) == tidy(directory) && command(&step.run).and_then(created).is_some_and(|name| tidy(&name) == ".venv")
}

/// The directory `python -m venv` creates, read from its argument list: `-m venv` first, or after the `py` launcher's
/// version (`py -3`); None for another command or one that creates several.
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
        if word == "--prompt" {
            words.next();
        } else if !word.starts_with('-') {
            directories.push(word);
        }
    }
    match directories.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}
