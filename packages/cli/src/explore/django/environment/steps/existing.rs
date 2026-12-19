//! The project's `.venv` that Poetry or Pipenv installs into when an earlier step created it: each uses a `.venv` beside
//! its project's manifest unless a setting says otherwise (Poetry's `virtualenvs.in-project`, Pipenv's
//! `PIPENV_VENV_IN_PROJECT`).

use super::redirects::has_option;
use super::{program, tidy};
use crate::environment::Step;
use crate::explore::typescript::prepare::shell::command;
use std::path::Path;

/// `.venv`, when `program` (Poetry or Pipenv, with `arguments`) installs into it: the step's directory in the repository
/// at `root` holds the project's manifest, and an earlier step in that directory created `.venv` there. None when an
/// option moves the project or installs outside an environment, or the project's `poetry.toml` may set where Poetry
/// installs.
pub(super) fn existing(program: &str, arguments: &[String], step: &Step, earlier: &[Step], root: &Path) -> Option<String> {
    let directory = root.join(&step.directory);
    let manifest = match program {
        "poetry" if !has_option(arguments, &["--directory", "-C", "--project", "-P"]) && !directory.join("poetry.toml").exists() => {
            "pyproject.toml"
        }
        "pipenv" if !arguments.iter().any(|word| word == "--system") => "Pipfile",
        _ => return None,
    };
    if !directory.join(manifest).is_file() {
        return None;
    }
    let here = tidy(&step.directory);
    earlier
        .iter()
        .any(|before| tidy(&before.directory) == here && command(&before.run).and_then(created).is_some_and(|name| tidy(&name) == ".venv"))
        .then(|| ".venv".to_owned())
}

/// The directory `python -m venv` creates, read from its argument list; None for another command or one that creates
/// several.
fn created(command: &[String]) -> Option<String> {
    let (program, arguments) = program(command)?;
    if !(program == "py" || program.starts_with("python")) {
        return None;
    }
    let at = arguments.windows(2).position(|pair| pair[0] == "-m" && pair[1] == "venv")?;
    let mut directories = Vec::new();
    let mut words = arguments[at + 2..].iter();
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
