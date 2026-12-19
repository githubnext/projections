//! What a declared prepare step installs and where: whether it installs Python packages, and the virtual environment it
//! installs them into.

use crate::environment::Step;
use crate::explore::typescript::prepare::shell::command;
use std::path::Path;

mod destination;
mod redirects;

use destination::destination;
use redirects::{REDIRECTS, redirects_understood};

/// Whether a prepare step may install Python packages: its command runs an installer (uv, pip, Poetry, Pipenv or PDM)
/// with its install subcommand. A shell script (`sh -c`, `cmd /c`), which explore doesn't read, may install them, so
/// its need says to set `inputs.python` rather than add a step.
pub(super) fn installs(run: &[String]) -> bool {
    match command(run) {
        Some(command) => installer(command),
        None => !run.is_empty(),
    }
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

/// The virtual environment a prepare step installs into, from the project's root, read from its argument list: where
/// its installer installs by that tool's rules. A venv's own `pip` or `python -m pip` installs into that venv, `uv sync`
/// into `.venv` or the `UV_PROJECT_ENVIRONMENT` it assigns, and an in-project Poetry or Pipenv into `.venv`. None when
/// the step runs a shell script (`sh -c`, `cmd /c`), which explore doesn't read, runs no installer, installs where its
/// tool picks or a setting passed in may move, or sits outside the project: then the person sets `inputs.python`.
/// `root` is the repository's, where the step's directory is.
pub(super) fn venv(step: &Step, root: &Path) -> Option<String> {
    let command = command(&step.run)?;
    if step
        .environment
        .iter()
        .any(|name| REDIRECTS.contains(&name.to_ascii_uppercase().as_str()))
    {
        return None;
    }
    let (program, arguments) = program(command)?;
    let assignments = &command[..command.len() - arguments.len() - 1];
    if !installer(command) || !redirects_understood(&program, arguments, assignments) {
        return None;
    }
    // Poetry reads a `poetry.toml` beside the project it finds from its directory, which may keep it from any `.venv`.
    let directory = root.join(&step.directory);
    let settings = directory
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(root))
        .any(|ancestor| ancestor.join("poetry.toml").is_file());
    let name = tidy(&destination(command, settings)?);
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

/// A directory's path with `/` separators and without `.` or empty parts, `/`-led when absolute.
fn tidy(name: &str) -> String {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    let lead = if name.starts_with(['/', '\\']) { "/" } else { "" };
    format!("{lead}{}", parts.join("/"))
}
