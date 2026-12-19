//! Where an installer installs, by the rules of the tool that runs it.

use super::redirects::{has_option, positional};
use super::{is_pip, program};

/// Where an installer installs, from its own argument list: None when it picks its own location or this can't tell.
/// `settings` is whether a `poetry.toml` may configure Poetry's environments.
pub(super) fn destination(command: &[String], settings: bool) -> Option<String> {
    let (program, arguments) = program(command)?;
    let assignments = &command[..command.len() - arguments.len() - 1];
    // A variable's value as the installer's own assignment sets it.
    let variable = |name: &str| {
        assignments
            .iter()
            .find_map(|word| word.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')))
    };
    // An installer told to read another directory's project installs for that one.
    let elsewhere = match program.as_str() {
        "uv" => &["--directory", "--project"][..],
        "poetry" => &["--directory", "-C", "--project", "-P"][..],
        _ => &[][..],
    };
    if has_option(arguments, elsewhere) {
        return None;
    }
    let path = command
        .iter()
        .find(|word| !word.contains('='))
        .map(String::as_str)
        .unwrap_or_default();
    match program.as_str() {
        // `--active` installs into the environment activated outside the step.
        "uv" if positional(arguments).first() == Some(&"sync") && !arguments.iter().any(|word| word == "--active") => {
            match variable("UV_PROJECT_ENVIRONMENT") {
                Some(value) if value.is_empty() || value.trim() != value => None,
                Some(value) => Some(value.to_owned()),
                None => Some(".venv".to_owned()),
            }
        }
        "poetry" | "pipenv" => {
            let (switch, on) = if program == "poetry" {
                ("POETRY_VIRTUALENVS_IN_PROJECT", "true")
            } else {
                ("PIPENV_VENV_IN_PROJECT", "1")
            };
            // `--system` installs outside any environment, and a `poetry.toml` may keep Poetry from creating one
            // (`virtualenvs.create = false`) or from the `.venv` it finds, whatever its in-project switch says.
            if arguments.iter().any(|word| word == "--system") || (program == "poetry" && settings) {
                return None;
            }
            (variable(switch) == Some(on)).then(|| ".venv".to_owned())
        }
        // `uv pip` installs into the environment active outside the step, or a `.venv` it finds.
        "uv" => None,
        // pip, or Python running it: a venv's own installs there; one found on `PATH`, where explore can't tell.
        _ => {
            if has_option(arguments, &["--target", "-t", "--prefix", "--root", "--user", "--python"]) {
                return None;
            }
            let parts: Vec<&str> = path.split(['/', '\\']).collect();
            let own = parts.windows(2).position(|pair| {
                let name = pair[1].to_ascii_lowercase();
                let name = name.trim_end_matches(".exe");
                matches!(pair[0], "bin" | "Scripts") && (is_pip(name) || name.starts_with("python") || name == "py")
            });
            own.filter(|at| *at > 0).map(|at| parts[..at].join("/"))
        }
    }
}
