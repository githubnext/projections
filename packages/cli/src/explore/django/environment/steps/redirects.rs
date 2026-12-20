//! The settings that move where an installer installs, and reading its options.

/// Variables that move where an installer installs. A step that names one, or has one passed in from outside, installs
/// where explore can't tell.
pub(super) const REDIRECTS: [&str; 18] = [
    "UV_PROJECT_ENVIRONMENT",
    "UV_PYTHON",
    "UV_SYSTEM_PYTHON",
    "VIRTUAL_ENV",
    "CONDA_PREFIX",
    "POETRY_VIRTUALENVS_IN_PROJECT",
    "POETRY_VIRTUALENVS_CREATE",
    "PIPENV_VENV_IN_PROJECT",
    "PIPENV_NO_VENV_IN_PROJECT",
    "PIPENV_CUSTOM_VENV_NAME",
    "PIPENV_IGNORE_VIRTUALENVS",
    "PIPENV_PIPFILE",
    "PIPENV_DOTENV_LOCATION",
    "PIPENV_DONT_LOAD_ENV",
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

/// Whether a command's program or arguments name one of the [`REDIRECTS`].
pub(super) fn redirected(program: &str, arguments: &[String]) -> bool {
    std::iter::once(program)
        .chain(arguments.iter().map(String::as_str))
        .any(names_redirect)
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
