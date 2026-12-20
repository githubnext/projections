//! The project's `.venv` that Poetry or Pipenv installs into when an earlier step created it: each uses a `.venv` beside
//! its project's manifest unless a setting says otherwise (Poetry's `virtualenvs.in-project`, Pipenv's
//! `PIPENV_VENV_IN_PROJECT`).

use super::redirects::has_option;
use super::settings::keeps_venv;
use super::{program, tidy};
use crate::environment::Step;
use crate::explore::typescript::prepare::shell::command;
use std::path::Path;

/// `.venv`, when `program` (Poetry or Pipenv, with `arguments`) installs into it: the step's directory in the repository
/// at `root` holds the project's manifest and leaves the tool's environment where it is ([`keeps_venv`]), and an earlier
/// step in that directory created `.venv` there. None for a dry run, or when an option moves the project or installs
/// outside an environment.
pub(super) fn existing(program: &str, arguments: &[String], step: &Step, earlier: &[Step], root: &Path) -> Option<String> {
    let directory = root.join(&step.directory);
    let manifest = match program {
        _ if has_option(arguments, &["--dry-run"]) => return None,
        "poetry" if !has_option(arguments, &["--directory", "-C", "--project", "-P"]) => "pyproject.toml",
        // `--extra-pip-args` passes pip options, which may install elsewhere.
        "pipenv" if !has_option(arguments, &["--system", "--extra-pip-args"]) => "Pipfile",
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
        // A value-taking option holds its value after `=`, or in the next word.
        if let Some((option, _)) = word.split_once('=') {
            VENV_OPTIONS.iter().find(|(known, value)| *known == option && *value)?;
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
