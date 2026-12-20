//! Where an installer installs, by the rules of the tool that runs it.

use super::redirects::{has_option, positional};
use super::{is_pip, program};

/// Where an installer installs, from its own argument list: None when it picks its own location or this can't tell.
pub(super) fn destination(command: &[String]) -> Option<String> {
    let (program, arguments) = program(command)?;
    match program.as_str() {
        // uv told to read another directory's project installs for that one, and `--active` into the environment
        // activated outside the step.
        "uv" if positional(arguments).first() == Some(&"sync") => {
            let elsewhere = has_option(arguments, &["--directory", "--project"]) || arguments.iter().any(|word| word == "--active");
            (!elsewhere).then(|| ".venv".to_owned())
        }
        // `uv pip` installs into the environment active outside the step, or a `.venv` it finds; Poetry and Pipenv into
        // one of their own, unless the project has a `.venv` (`existing`) or a setting explore doesn't see moves it.
        "uv" | "poetry" | "pipenv" => None,
        // pip, or Python running it: a venv's own installs there; one found on `PATH`, where explore can't tell.
        _ => {
            if has_option(arguments, &["--target", "-t", "--prefix", "--root", "--user", "--python"]) {
                return None;
            }
            let parts: Vec<&str> = command[0].split(['/', '\\']).collect();
            let own = parts.windows(2).position(|pair| {
                let name = pair[1].to_ascii_lowercase();
                let name = name.trim_end_matches(".exe");
                matches!(pair[0], "bin" | "Scripts") && (is_pip(name) || name.starts_with("python") || name == "py")
            });
            own.filter(|at| *at > 0).map(|at| parts[..at].join("/"))
        }
    }
}
