//! What the commands before an installer have done: the environment they activated, the variables they exported, the
//! environments they created and how Poetry is configured.

use super::{program, tidy};
use std::collections::{BTreeMap, BTreeSet};

/// Variables that move where an installer installs. A step that sets or names one other than as [`super::venv`] reads
/// it (an installer's own `NAME=value`, or `export` or `set` before it, for the three it understands) installs where
/// explore can't tell, as does one passed in from outside.
pub(super) const REDIRECTS: [&str; 14] = [
    "UV_PROJECT_ENVIRONMENT",
    "UV_PYTHON",
    "UV_SYSTEM_PYTHON",
    "VIRTUAL_ENV",
    "CONDA_PREFIX",
    "POETRY_VIRTUALENVS_IN_PROJECT",
    "POETRY_VIRTUALENVS_CREATE",
    "PIPENV_VENV_IN_PROJECT",
    "PIPENV_CUSTOM_VENV_NAME",
    "PIPENV_IGNORE_VIRTUALENVS",
    "PIP_TARGET",
    "PIP_PREFIX",
    "PIP_USER",
    "PIP_ROOT",
];

/// What a step's commands have done so far, as an installer after them sees it.
#[derive(Default)]
pub(super) struct Shell<'a> {
    /// The variables `export` or `set` assigned, by name.
    pub(super) exported: BTreeMap<&'a str, &'a str>,
    /// The virtual environment `activate` entered.
    pub(super) active: Option<String>,
    /// The virtual environments created (`-m venv`, `virtualenv`, `uv venv`).
    pub(super) created: BTreeSet<String>,
    /// Whether `poetry config virtualenvs.in-project true` ran.
    pub(super) poetry_in_project: bool,
}

impl<'a> Shell<'a> {
    /// Follows a command an installer may come after: the environment it activates, the variables it exports, the
    /// environment it creates and Poetry's in-project setting. None when it sets or names a variable that redirects
    /// installers other than as [`super::venv`] reads it, or changes Poetry's environments otherwise.
    pub(super) fn follow(&mut self, command: &'a [String], cmd: bool) -> Option<()> {
        if let Some(directory) = activated(command, cmd) {
            self.active = Some(tidy(&directory));
            return Some(());
        }
        if let Some(assignments) = exported(command, cmd) {
            for (name, value) in assignments {
                // Only the variables an installer's destination is read from may be set; anything else redirects it.
                if REDIRECTS.contains(&name) && !understood(name) {
                    return None;
                }
                self.exported.insert(name, value);
            }
            return Some(());
        }
        // A shell variable that isn't exported reaches no installer, unless it is one that redirects them.
        let Some((program, arguments)) = program(command) else {
            return (!command.iter().any(|word| REDIRECTS.iter().any(|redirect| word.contains(redirect)))).then_some(());
        };
        let assignments = &command[..command.len() - arguments.len() - 1];
        if !redirects_understood(&program, arguments, assignments) {
            return None;
        }
        if let Some(created) = creates(&program, arguments) {
            self.created.insert(tidy(&created));
        }
        if program == "poetry" && positional(arguments).first() == Some(&"config") {
            match positional(arguments).as_slice() {
                ["config", "virtualenvs.in-project", "true"] if !arguments.iter().any(|word| word == "--unset") => {
                    self.poetry_in_project = true;
                }
                ["config", key, ..] if key.starts_with("virtualenvs.") => return None,
                _ => {}
            }
        }
        Some(())
    }
}

/// Whether [`super::venv`] reads `name`'s value: `UV_PROJECT_ENVIRONMENT`, `POETRY_VIRTUALENVS_IN_PROJECT` and
/// `PIPENV_VENV_IN_PROJECT`.
fn understood(name: &str) -> bool {
    matches!(
        name,
        "UV_PROJECT_ENVIRONMENT" | "POETRY_VIRTUALENVS_IN_PROJECT" | "PIPENV_VENV_IN_PROJECT"
    )
}

/// Whether a command names the [`REDIRECTS`] only as [`super::venv`] reads them: as its own `NAME=value` for the
/// installer that reads it (`uv sync`'s `UV_PROJECT_ENVIRONMENT`, Poetry's and Pipenv's in-project switch), and nowhere
/// else.
fn redirects_understood(program: &str, arguments: &[String], assignments: &[String]) -> bool {
    let subcommand = positional(arguments).first().copied();
    let reads = |name: &str| match name {
        "UV_PROJECT_ENVIRONMENT" => program == "uv" && subcommand == Some("sync"),
        "POETRY_VIRTUALENVS_IN_PROJECT" => program == "poetry" && subcommand == Some("install"),
        "PIPENV_VENV_IN_PROJECT" => program == "pipenv" && matches!(subcommand, Some("install" | "sync")),
        _ => false,
    };
    let assigned = assignments.iter().all(|word| {
        let name = word.split('=').next().unwrap_or_default();
        !REDIRECTS.contains(&name) || reads(name)
    });
    let named = std::iter::once(program)
        .chain(arguments.iter().map(String::as_str))
        .any(|word| REDIRECTS.iter().any(|redirect| word.contains(redirect)));
    assigned && !named
}

/// The words of `arguments` that aren't options.
pub(super) fn positional(arguments: &[String]) -> Vec<&str> {
    arguments.iter().map(String::as_str).filter(|word| !word.starts_with('-')).collect()
}

/// The virtual environment `activate` enters: `source DIR/bin/activate` or `. DIR/bin/activate`, or
/// `DIR\Scripts\activate` (`.bat`, or with `call`) in a `cmd` script. Run rather than sourced in sh, it activates
/// nothing.
fn activated(command: &[String], cmd: bool) -> Option<String> {
    let script = match command {
        [program, script] if !cmd && matches!(program.as_str(), "source" | ".") => script,
        [program, script] if cmd && program.eq_ignore_ascii_case("call") => script,
        [script] if cmd => script,
        _ => return None,
    };
    let parts: Vec<&str> = script.split(['/', '\\']).collect();
    let [directory @ .., folder, file] = parts.as_slice() else {
        return None;
    };
    let file = file.to_ascii_lowercase();
    (matches!(*folder, "bin" | "Scripts") && matches!(file.as_str(), "activate" | "activate.bat") && !directory.is_empty())
        .then(|| directory.join("/"))
}

/// The variables an `export` (or a `cmd` script's `set`) assigns: every argument `NAME=value`; None for another
/// command, or one that assigns nothing it can read (`export NAME`, `set /p`).
fn exported(command: &[String], cmd: bool) -> Option<Vec<(&str, &str)>> {
    let (keyword, arguments) = command.split_first()?;
    let assigns = keyword == "export" || (cmd && keyword.eq_ignore_ascii_case("set"));
    if !assigns {
        return None;
    }
    let pairs: Vec<(&str, &str)> = arguments.iter().filter_map(|word| word.split_once('=')).collect();
    // A word that assigns nothing (`export NAME`, `set /a`) may still name a redirect: read it as a command.
    (!pairs.is_empty() && pairs.len() == arguments.len()).then_some(pairs)
}

/// The virtual environment a command creates: `python -m venv DIR`, `python -m virtualenv DIR`, `virtualenv DIR` or
/// `uv venv [DIR]` (`.venv` by default). The destination is the first argument that is neither an option nor the
/// value of `--prompt` or `--python`.
fn creates(program: &str, arguments: &[String]) -> Option<String> {
    let after = if program == "uv" && arguments.first().is_some_and(|word| word == "venv") {
        &arguments[1..]
    } else if program == "virtualenv" {
        arguments
    } else {
        let at = arguments
            .windows(2)
            .position(|pair| pair[0] == "-m" && matches!(pair[1].as_str(), "venv" | "virtualenv"))?;
        &arguments[at + 2..]
    };
    let mut words = after.iter();
    while let Some(word) = words.next() {
        if matches!(word.as_str(), "--prompt" | "--python" | "-p") {
            words.next();
        } else if !word.starts_with('-') {
            return Some(word.clone());
        }
    }
    (program == "uv").then(|| ".venv".to_owned())
}
