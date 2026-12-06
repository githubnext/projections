//! What a `django-schema` proposal needs of every revision's environment: it
//! imports the project, so each revision a sweep or comparison reads needs
//! Python with the project's dependencies installed. Explore proposes the
//! prepare step that installs them into `.venv` (by the project's lockfile:
//! uv, Poetry, Pipenv, or pip with its requirements or its own package) and
//! `inputs.python` for the interpreter there, and the proposal needs the step
//! until the environment file declares one that installs Python packages.

use serde_json::{Value, json};
use std::path::Path;

/// The interpreter of the virtual environment the proposed step creates, from the project's root.
const PYTHON: &str = "./.venv/bin/python";

/// Sets the proposal's `inputs.python` and returns the environment it needs: nothing once the environment file
/// declares a prepare step that installs Python packages.
pub(super) fn prepare(definition: &mut Value, root: &Path, files: &[String]) -> Vec<Value> {
    let project = crate::project::directory(root);
    let steps = super::super::typescript::prepare::steps(&project);
    if let Some(step) = steps.iter().find(|step| installs(&step.run)) {
        if in_project(&step.run) {
            definition["inputs"]["python"] = json!(PYTHON);
        }
        return Vec::new();
    }
    let step = proposed(files);
    definition["inputs"]["python"] = json!(PYTHON);
    let file = format!("{}/{}", crate::project::directories()[0], crate::environment::FILE);
    vec![json!({
        "kind": "environment",
        "blocking": true,
        "message": format!(
            "it imports the project, so every revision a sweep or comparison reads needs Python with the project's dependencies, and no prepare step installs them: add one to {file}, which runs in each revision's workspace (with --trust), such as {step}"
        ),
        "prepare": step,
    })]
}

/// Whether a prepare step's command installs Python packages.
fn installs(run: &[String]) -> bool {
    let line = run.join(" ");
    [
        "uv sync",
        "uv pip install",
        "pip install",
        "poetry install",
        "pipenv install",
        "pipenv sync",
        "pdm install",
        "pdm sync",
    ]
    .iter()
    .any(|installer| line.contains(installer))
}

/// Whether a prepare step installs into the project's `.venv`.
fn in_project(run: &[String]) -> bool {
    let line = run.join(" ");
    ["uv sync", ".venv", "VIRTUALENVS_IN_PROJECT=true", "PIPENV_VENV_IN_PROJECT=1"]
        .iter()
        .any(|sign| line.contains(sign))
}

/// The prepare step that installs the project's dependencies into `.venv`, by the files among `files` that pin them.
fn proposed(files: &[String]) -> Value {
    let has = |file: &str| files.iter().any(|listed| listed == file);
    let shell = |script: String| vec!["sh".to_owned(), "-c".to_owned(), script];
    let (run, key): (Vec<String>, Vec<String>) = if has("uv.lock") {
        (
            ["uv", "sync", "--frozen"].map(str::to_owned).to_vec(),
            vec!["uv.lock".into(), "pyproject.toml".into()],
        )
    } else if has("poetry.lock") {
        (
            shell("POETRY_VIRTUALENVS_IN_PROJECT=true poetry install --no-root --no-interaction".into()),
            vec!["poetry.lock".into(), "pyproject.toml".into()],
        )
    } else if has("Pipfile.lock") {
        (shell("PIPENV_VENV_IN_PROJECT=1 pipenv sync".into()), vec!["Pipfile.lock".into()])
    } else if let Some(requirements) = requirements(files) {
        (
            shell(format!("python3 -m venv .venv && .venv/bin/pip install -r {requirements}")),
            vec![requirements.to_owned()],
        )
    } else {
        (
            shell("python3 -m venv .venv && .venv/bin/pip install -e .".into()),
            ["pyproject.toml", "setup.py", "setup.cfg"]
                .into_iter()
                .filter(|file| has(file))
                .map(str::to_owned)
                .collect(),
        )
    };
    // A nested project's step runs in its directory; keys are repository-relative.
    let prefix = crate::project::prefix();
    let key: Vec<String> = match prefix {
        "" => key,
        prefix => key.into_iter().map(|file| format!("{prefix}/{file}")).collect(),
    };
    let mut step = json!({"id": "python", "run": run, "key": key});
    if !prefix.is_empty() {
        step["directory"] = json!(prefix);
    }
    step
}

/// The requirements file that installs the project: `requirements.txt`, else a base or production one, else the first.
fn requirements(files: &[String]) -> Option<&str> {
    let listed: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|file| {
            let (directory, name) = file.rsplit_once('/').unwrap_or(("", file));
            name.ends_with(".txt") && (name.starts_with("requirements") && directory.is_empty() || directory == "requirements")
        })
        .collect();
    [
        "requirements.txt",
        "requirements/base.txt",
        "requirements/production.txt",
        "requirements/prod.txt",
    ]
    .into_iter()
    .find(|preferred| listed.contains(preferred))
    .or_else(|| listed.first().copied())
}
