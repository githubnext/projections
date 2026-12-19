//! The settings that move where an installer installs, and reading its options.

/// Variables that move where an installer installs. A step that sets or names one other than as [`super::venv`] reads
/// it (an installer's own `NAME=value`, for the three it understands) installs where explore can't tell, as does one
/// passed in from outside.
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

/// Whether a word names one of the [`REDIRECTS`], in any case (Windows ignores it).
fn names_redirect(word: &str) -> bool {
    let word = word.to_ascii_uppercase();
    REDIRECTS.iter().any(|redirect| word.contains(redirect))
}

/// Whether a command names the [`REDIRECTS`] only as [`super::venv`] reads them: as its own `NAME=value` for the
/// installer that reads it (`uv sync`'s `UV_PROJECT_ENVIRONMENT`, Poetry's and Pipenv's in-project switch), and nowhere
/// else.
pub(super) fn redirects_understood(program: &str, arguments: &[String], assignments: &[String]) -> bool {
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
        .any(names_redirect);
    assigned && !named
}

/// The words of `arguments` that aren't options.
pub(super) fn positional(arguments: &[String]) -> Vec<&str> {
    arguments.iter().map(String::as_str).filter(|word| !word.starts_with('-')).collect()
}

/// Whether `arguments` hold one of `options`, alone or with its `=value`, or a short one with its value joined on.
pub(super) fn has_option(arguments: &[String], options: &[&str]) -> bool {
    arguments.iter().any(|word| {
        options.iter().any(|option| {
            word == option
                || word
                    .strip_prefix(option)
                    .is_some_and(|rest| rest.starts_with('=') || (option.len() == 2 && !option.starts_with("--")))
        })
    })
}
