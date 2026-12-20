//! What a declared prepare step installs and where: whether it installs Python packages, and the virtual environment it
//! installs them into.

use crate::environment::Step;
use crate::explore::typescript::prepare::shell::command;
use std::path::Path;

mod destination;
mod existing;
mod redirects;
mod settings;

use destination::destination;
pub(super) use existing::creates_venv;
use existing::existing;
use redirects::{REDIRECTS, redirected};
use settings::explicit_pipenv;
pub(super) use settings::keeps_venv;

/// Whether a prepare step may install Python packages: its command runs an installer (uv, pip, Poetry, Pipenv or PDM)
/// with its install subcommand. A shell script (`sh -c`, `cmd /c`), which explore doesn't read, may install them, so
/// its need says to set `inputs.python` rather than add a step.
pub(super) fn installs(run: &[String]) -> bool {
    opaque(run) || command(run).is_some_and(installer)
}

/// Whether a step runs Pipenv in a project that doesn't say itself to use its `.venv` ([`explicit_pipenv`]), in the
/// repository at `root`.
pub(super) fn implicit_pipenv(step: &Step, root: &Path) -> bool {
    command(&step.run).and_then(program).is_some_and(|(program, _)| program == "pipenv") && !explicit_pipenv(root, &step.directory)
}

/// Whether a step runs a shell script (`sh -c`, `cmd /c`), which explore doesn't read.
pub(super) fn opaque(run: &[String]) -> bool {
    !run.is_empty() && command(run).is_none()
}

/// Whether a command runs an installer with its install subcommand.
fn installer(command: &[String]) -> bool {
    {
        let Some((program, arguments)) = program(command) else {
            return false;
        };
        let subcommands: Vec<&str> = arguments.iter().map(String::as_str).filter(|word| !word.starts_with('-')).collect();
        let pip = |subcommands: &[&str]| subcommands.first() == Some(&"install");
        // Help prints usage, and Poetry's `--only-root` installs the project without its dependencies.
        let installs_nothing = |options: &[&str]| arguments.iter().any(|word| options.contains(&word.as_str()));
        match program.as_str() {
            "uv" => matches!(subcommands.as_slice(), ["sync", ..] | ["pip", "install", ..]),
            "poetry" => subcommands.first() == Some(&"install") && !installs_nothing(&["--help", "-h", "--only-root"]),
            "pipenv" => matches!(subcommands.first(), Some(&("install" | "sync"))) && !installs_nothing(&["--help", "-h"]),
            "pdm" => matches!(subcommands.first(), Some(&("install" | "sync"))),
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

/// A command's program, the file name of its first word without a `.exe` extension, lowercase, and its arguments. A
/// leading `NAME=value` is that program too: no shell runs the step to read it as an assignment.
fn program(command: &[String]) -> Option<(String, &[String])> {
    let (program, arguments) = command.split_first()?;
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).to_ascii_lowercase();
    let name = match name.strip_suffix(".exe") {
        Some(stem) => stem.to_owned(),
        None => name,
    };
    Some((name, arguments))
}

/// The virtual environment a prepare step installs into, from the project's root, read from its argument list and those
/// of the `earlier` steps: where its installer installs by that tool's rules, in the repository at `root`. A venv's own
/// `pip` or `python -m pip` installs into that venv, `uv sync` into `.venv`, and Poetry or Pipenv into the project's
/// `.venv` an earlier step created. None when the step runs a shell script (`sh -c`, `cmd /c`), which explore doesn't
/// read, runs no installer, installs where its tool picks or a setting passed in may move, or sits outside the project:
/// then the person sets `inputs.python`.
pub(super) fn venv(step: &Step, earlier: &[Step], root: &Path) -> Option<String> {
    let command = command(&step.run)?;
    if step
        .environment
        .iter()
        .any(|name| REDIRECTS.contains(&name.to_ascii_uppercase().as_str()))
    {
        return None;
    }
    let (program, arguments) = program(command)?;
    if !installer(command) || redirected(&program, arguments) {
        return None;
    }
    let name = match destination(command) {
        Some(name) => tidy(&name),
        None => existing(&program, arguments, step, earlier, root)?,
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

/// A directory's path with `/` separators and without `.` or empty parts, `/`-led when absolute.
fn tidy(name: &str) -> String {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    let lead = if name.starts_with(['/', '\\']) { "/" } else { "" };
    format!("{lead}{}", parts.join("/"))
}
