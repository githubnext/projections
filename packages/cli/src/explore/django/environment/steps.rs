//! What a declared prepare step installs and where: whether it installs Python packages, and the virtual environment it
//! installs them into.

use crate::environment::Step;
use std::collections::BTreeSet;

/// Whether a prepare step's command installs Python packages: one of its commands runs an installer (uv, pip, Poetry,
/// Pipenv or PDM) with its install subcommand. A script this can't read installs them when its text names one, so its
/// need says to set `inputs.python` rather than add a step.
pub(super) fn installs(run: &[String]) -> bool {
    let Some(commands) = commands(run) else {
        let line = run.join(" ");
        return [
            "uv sync",
            "pip install",
            "pip3 install",
            "poetry install",
            "pipenv install",
            "pipenv sync",
            "pdm install",
            "pdm sync",
        ]
        .iter()
        .any(|installer| line.contains(installer));
    };
    commands.iter().any(|command| installer(command))
}

/// Whether a command runs an installer with its install subcommand.
fn installer(command: &[String]) -> bool {
    {
        let Some((program, arguments)) = program(command) else {
            return false;
        };
        let subcommands: Vec<&str> = arguments.iter().map(String::as_str).filter(|word| !word.starts_with('-')).collect();
        let pip = |subcommands: &[&str]| subcommands.first() == Some(&"install");
        match program.as_str() {
            "uv" => matches!(subcommands.as_slice(), ["sync", ..] | ["pip", "install", ..]),
            "poetry" => subcommands.first() == Some(&"install"),
            "pipenv" | "pdm" => matches!(subcommands.first(), Some(&("install" | "sync"))),
            program if is_pip(program) => pip(&subcommands),
            program if program == "py" || program.starts_with("python") => arguments
                .windows(2)
                .position(|pair| pair[0] == "-m" && is_pip(&pair[1]))
                .is_some_and(|at| {
                    pip(&arguments[at + 2..]
                        .iter()
                        .map(String::as_str)
                        .filter(|word| !word.starts_with('-'))
                        .collect::<Vec<_>>())
                }),
            _ => false,
        }
    }
}

/// Whether `program` is pip: `pip`, `pip3` or a versioned `pip3.12`.
fn is_pip(program: &str) -> bool {
    program
        .strip_prefix("pip")
        .is_some_and(|version| version.chars().all(|character| character.is_ascii_digit() || character == '.'))
}

/// A command's program, its file name without a `.exe` extension, lowercase, and its arguments: the words after any
/// leading `NAME=value` assignments.
fn program(command: &[String]) -> Option<(String, &[String])> {
    let at = command.iter().position(|word| !word.contains('='))?;
    let name = command[at].rsplit(['/', '\\']).next().unwrap_or(&command[at]).to_ascii_lowercase();
    let name = match name.strip_suffix(".exe") {
        Some(stem) => stem.to_owned(),
        None => name,
    };
    Some((name, &command[at + 1..]))
}

/// The virtual environment a prepare step installs into, from the project's root: the directory whose `pip` (or
/// `python -m pip`) installs, else `uv sync`'s (`.venv` or the step's `UV_PROJECT_ENVIRONMENT`), else `.venv` for an
/// in-project Poetry or Pipenv, else the one `-m venv` creates, in the step's directory. None when this can't tell: a
/// script it can't read, or one that changes directory, several environments it could be, an installer that picks its
/// own location, or a step outside the project.
pub(super) fn venv(step: &Step) -> Option<String> {
    let commands = commands(&step.run)?;
    if commands.iter().any(|command| matches!(command[0].as_str(), "cd" | "pushd")) {
        return None;
    }
    let words = || commands.iter().flatten().map(String::as_str);
    let created: BTreeSet<String> = commands
        .iter()
        .filter_map(|command| {
            let at = command.windows(2).position(|pair| pair[0] == "-m" && pair[1] == "venv")?;
            // The destination is the first argument that is neither an option nor `--prompt`'s value.
            let mut arguments = command[at + 2..].iter();
            while let Some(word) = arguments.next() {
                if word == "--prompt" {
                    arguments.next();
                } else if !word.starts_with('-') {
                    return Some(word.clone());
                }
            }
            None
        })
        .collect();
    // A virtual environment's `pip` or `python -m pip` that installs, run as a command: `<venv>/bin/pip`,
    // `<venv>/bin/python`, or `<venv>\Scripts\pip.exe` on Windows.
    let used: BTreeSet<String> = commands
        .iter()
        .filter(|command| installer(command))
        .filter_map(|command| command.iter().find(|word| !word.contains('=')))
        .filter_map(|word| {
            let parts: Vec<&str> = word.split(['/', '\\']).collect();
            let at = parts.windows(2).position(|pair| {
                let name = pair[1].to_ascii_lowercase();
                let name = name.trim_end_matches(".exe");
                matches!(pair[0], "bin" | "Scripts") && (is_pip(name) || name.starts_with("python"))
            })?;
            (at > 0).then(|| parts[..at].join("/"))
        })
        .collect();
    let mut installed: BTreeSet<String> = used.iter().map(|name| tidy(name)).collect();
    installed.extend(synced(step, &commands)?.map(|name| tidy(&name)));
    // An in-project Poetry or Pipenv installs into `.venv`.
    let in_project = words().any(|word| matches!(word, "POETRY_VIRTUALENVS_IN_PROJECT=true" | "PIPENV_VENV_IN_PROJECT=1"));
    if in_project
        && commands.iter().any(|command| {
            installer(command) && program(command).is_some_and(|(program, _)| matches!(program.as_str(), "poetry" | "pipenv"))
        })
    {
        installed.insert(".venv".to_owned());
    }
    // The environment the packages are installed into: the one every installer names (a `pip`'s, uv's, an in-project
    // Poetry's or Pipenv's), else the only one created; none when they name several, or several were created.
    let only = |names: BTreeSet<String>| (names.len() == 1).then(|| names.into_iter().next()).flatten();
    let name = if installed.is_empty() {
        only(created.iter().map(|name| tidy(name)).collect())?
    } else {
        only(installed)?
    };
    // One outside the step's directory (absolute, or above it) isn't found from the project's root.
    if name.starts_with('/') || name.contains(':') || name.split('/').any(|part| part == "..") || name.is_empty() {
        return None;
    }
    // The step's directory is repository-relative; the interpreter is found from the project's root.
    let directory: Vec<&str> = step.directory.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let prefix: Vec<&str> = crate::project::prefix().split('/').filter(|part| !part.is_empty()).collect();
    let inside = directory.strip_prefix(prefix.as_slice())?;
    Some(
        inside
            .iter()
            .copied()
            .chain(std::iter::once(name.as_str()))
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Where a step's `uv sync` installs: `.venv`, or the `UV_PROJECT_ENVIRONMENT` its own command sets. `Some(None)` when
/// it runs none; None when explore can't tell: `--active`, or the variable set elsewhere in the step or passed in.
fn synced(step: &Step, commands: &[Vec<String>]) -> Option<Option<String>> {
    let Some(command) = commands.iter().find(|command| {
        program(command).is_some_and(|(program, arguments)| program == "uv" && arguments.first().is_some_and(|word| word == "sync"))
    }) else {
        return Some(None);
    };
    let (_, arguments) = program(command)?;
    let assignments = &command[..command.len() - arguments.len() - 1];
    let own = assignments.iter().find_map(|word| word.strip_prefix("UV_PROJECT_ENVIRONMENT="));
    let named = commands
        .iter()
        .flatten()
        .filter(|word| word.contains("UV_PROJECT_ENVIRONMENT"))
        .count();
    let elsewhere = named > usize::from(own.is_some()) || step.environment.iter().any(|name| name == "UV_PROJECT_ENVIRONMENT");
    if arguments.iter().any(|word| word == "--active") || elsewhere {
        return None;
    }
    Some(Some(own.unwrap_or(".venv").to_owned()))
}

/// A directory's path with `/` separators and without `.` or empty parts, `/`-led when absolute.
fn tidy(name: &str) -> String {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    let lead = if name.starts_with(['/', '\\']) { "/" } else { "" };
    format!("{lead}{}", parts.join("/"))
}

/// A step's commands, each its words: a `cmd /c` script's (`cmd`, `cmd.exe` or a path to it) as
/// [`super::cmd::commands`] reads it, or as the shared reader reads a `sh -c` script and any other command. None for a
/// script this can't read.
fn commands(run: &[String]) -> Option<Vec<Vec<String>>> {
    match run {
        [shell, flag, script]
            if program(std::slice::from_ref(shell)).is_some_and(|(name, _)| name == "cmd") && flag.eq_ignore_ascii_case("/c") =>
        {
            super::cmd::commands(script)
        }
        _ => crate::explore::typescript::prepare::shell::commands(run),
    }
}
