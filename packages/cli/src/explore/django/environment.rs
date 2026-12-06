//! What a `django-schema` proposal needs of every revision's environment: it
//! imports the project, so each revision a sweep or comparison reads needs
//! Python with the project's dependencies installed. Explore proposes the
//! prepare step that installs them into `.venv` (by the project's lockfile:
//! uv, Poetry, Pipenv, or pip with its requirements or its own package) and
//! `inputs.python` for the interpreter there, and the proposal needs the step
//! until the environment file declares one that installs Python packages. A
//! declared step's interpreter is the virtual environment it installs into,
//! from the project's root; one explore can't locate needs `inputs.python`.

use crate::environment::Step;
use serde_json::{Value, json};
use std::path::Path;

/// The interpreter of the virtual environment `venv` (from the project's root), as this platform lays it out.
fn interpreter(venv: &str) -> String {
    let venv = venv.trim_start_matches("./");
    let venv = if venv.is_empty() { "." } else { venv };
    if cfg!(windows) {
        format!("./{venv}/Scripts/python.exe")
    } else {
        format!("./{venv}/bin/python")
    }
}

/// Sets the proposal's `inputs.python` and returns the environment it needs: nothing once the environment file
/// declares a prepare step that installs Python packages into a virtual environment explore can locate.
pub(super) fn prepare(definition: &mut Value, root: &Path, files: &[String]) -> Vec<Value> {
    let project = crate::project::directory(root);
    let steps = super::super::typescript::prepare::steps(&project);
    if let Some(step) = steps.iter().find(|step| installs(&step.run)) {
        return match venv(step) {
            Some(venv) => {
                definition["inputs"]["python"] = json!(interpreter(&venv));
                Vec::new()
            }
            None => vec![json!({"kind": "configuration", "blocking": true, "message": format!(
                "the prepare step {} installs the project's Python packages, but not into a virtual environment in the project explore can locate: set inputs.python to the interpreter it installs them for",
                step.id
            )})],
        };
    }
    definition["inputs"]["python"] = json!(interpreter(".venv"));
    let file = format!("{}/{}", crate::project::directories()[0], crate::environment::FILE);
    let mut need = json!({"kind": "environment", "blocking": true});
    match proposed(files) {
        Some(step) => {
            need["message"] = json!(format!(
                "it imports the project, so every revision a sweep or comparison reads needs Python with the project's dependencies, and no prepare step installs them: add one to {file}, which runs in each revision's workspace (with --trust), such as {step}"
            ));
            need["prepare"] = step;
        }
        None => {
            need["message"] = json!(format!(
                "it imports the project, so every revision a sweep or comparison reads needs Python with the project's dependencies, and no prepare step installs them: add one to {file} that installs them into .venv, which runs in each revision's workspace (with --trust)"
            ));
        }
    }
    vec![need]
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

/// The virtual environment a prepare step installs into, from the project's root: `.venv` for `uv sync` and an
/// in-project Poetry or Pipenv, or the directory `-m venv` creates or whose `pip` installs, in the step's directory.
/// None when this can't tell: a script it can't read, or one that changes directory, an installer that picks its own
/// location, or a step outside the project.
fn venv(step: &Step) -> Option<String> {
    let commands = super::super::typescript::prepare::shell::commands(&step.run)?;
    if commands.iter().any(|command| matches!(command[0].as_str(), "cd" | "pushd")) {
        return None;
    }
    let words = || commands.iter().flatten().map(String::as_str);
    let created = commands.iter().find_map(|command| {
        let at = command.windows(2).position(|pair| pair[0] == "-m" && pair[1] == "venv")?;
        command[at + 2..].iter().find(|word| !word.starts_with('-')).cloned()
    });
    // A virtual environment's `pip`: `<venv>/bin/pip`, or `<venv>\\Scripts\\pip.exe` on Windows.
    let used = words().find_map(|word| {
        let parts: Vec<&str> = word.split(['/', '\\']).collect();
        let at = parts
            .windows(2)
            .position(|pair| matches!(pair[0], "bin" | "Scripts") && pair[1].starts_with("pip"))?;
        (at > 0).then(|| parts[..at].join("/"))
    });
    let in_project = words().any(|word| matches!(word, "POETRY_VIRTUALENVS_IN_PROJECT=true" | "PIPENV_VENV_IN_PROJECT=1"))
        || commands
            .iter()
            .any(|command| command.len() > 1 && command[0] == "uv" && command[1] == "sync");
    let name = created.or(used).or_else(|| in_project.then(|| ".venv".to_owned()))?;
    let name = name.trim_start_matches("./").trim_end_matches('/');
    // The step's directory is repository-relative; the interpreter is found from the project's root.
    let directory: Vec<&str> = step.directory.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let prefix: Vec<&str> = crate::project::prefix().split('/').filter(|part| !part.is_empty()).collect();
    let inside = directory.strip_prefix(prefix.as_slice())?;
    Some(inside.iter().copied().chain(std::iter::once(name)).collect::<Vec<_>>().join("/"))
}

/// A command run in a shell, on this platform.
fn shell(unix: &str, windows: &str) -> Vec<String> {
    if cfg!(windows) {
        vec!["cmd".into(), "/c".into(), windows.into()]
    } else {
        vec!["sh".into(), "-c".into(), unix.into()]
    }
}

/// The prepare step that installs the project's dependencies into `.venv`, by the files among `files` that pin them;
/// none when the project's root has no Python dependency manifest.
fn proposed(files: &[String]) -> Option<Value> {
    let has = |file: &str| files.iter().any(|listed| listed == file);
    let (run, key): (Vec<String>, Vec<String>) = if has("uv.lock") {
        (
            ["uv", "sync", "--frozen"].map(str::to_owned).to_vec(),
            vec!["uv.lock".into(), "pyproject.toml".into()],
        )
    } else if has("poetry.lock") {
        (
            shell(
                "POETRY_VIRTUALENVS_IN_PROJECT=true poetry install --no-root --no-interaction",
                "set POETRY_VIRTUALENVS_IN_PROJECT=true&& poetry install --no-root --no-interaction",
            ),
            vec!["poetry.lock".into(), "pyproject.toml".into()],
        )
    } else if has("Pipfile.lock") {
        (
            shell("PIPENV_VENV_IN_PROJECT=1 pipenv sync", "set PIPENV_VENV_IN_PROJECT=1&& pipenv sync"),
            vec!["Pipfile.lock".into()],
        )
    } else if let Some(requirements) = requirements(files) {
        (
            shell(
                &format!("python3 -m venv .venv && .venv/bin/pip install -r {requirements}"),
                &format!("python -m venv .venv && .venv\\Scripts\\pip install -r {requirements}"),
            ),
            // A requirements file may include or constrain with others (`-r`, `-c`) beside it.
            vec!["requirements*.txt".into(), "requirements/**".into(), "constraints*.txt".into()],
        )
    } else {
        let manifests: Vec<String> = ["pyproject.toml", "setup.py", "setup.cfg"]
            .into_iter()
            .filter(|file| has(file))
            .map(str::to_owned)
            .collect();
        if manifests.is_empty() {
            return None;
        }
        (
            shell(
                "python3 -m venv .venv && .venv/bin/pip install -e .",
                "python -m venv .venv && .venv\\Scripts\\pip install -e .",
            ),
            manifests,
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
    Some(step)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn step(run: &[&str], directory: &str) -> Step {
        Step {
            id: "deps".into(),
            run: run.iter().map(|word| (*word).to_owned()).collect(),
            key: vec![],
            directory: directory.into(),
            environment: vec![],
            timeout_ms: 600_000,
        }
    }

    #[test]
    fn a_step_s_virtual_environment_is_where_it_installs_from_the_project_s_root() {
        assert_eq!(venv(&step(&["uv", "sync", "--frozen"], ".")).as_deref(), Some(".venv"));
        assert_eq!(venv(&step(&["uv", "sync"], "tools")).as_deref(), Some("tools/.venv"));
        let pip = ["sh", "-c", "python3 -m venv env && env/bin/pip install -r requirements.txt"];
        assert_eq!(venv(&step(&pip, "")).as_deref(), Some("env"));
        assert_eq!(
            venv(&step(&["sh", "-c", "PIPENV_VENV_IN_PROJECT=1 pipenv sync"], "")).as_deref(),
            Some(".venv")
        );
        // A script that changes directory, or an installer that picks its own location, can't be located.
        assert_eq!(venv(&step(&["sh", "-c", "cd web && uv sync"], "")), None);
        assert_eq!(venv(&step(&["poetry", "install"], "")), None);
        let expected = if cfg!(windows) {
            "./tools/.venv/Scripts/python.exe"
        } else {
            "./tools/.venv/bin/python"
        };
        assert_eq!(interpreter("tools/.venv"), expected);
    }

    #[test]
    fn proposed_steps_key_every_file_that_pins_the_dependencies() {
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let step = proposed(&files(&["requirements.txt", "requirements/dev.txt"])).unwrap();
        assert_eq!(step["key"], json!(["requirements*.txt", "requirements/**", "constraints*.txt"]));
        assert!(step["run"][2].as_str().unwrap().ends_with("install -r requirements.txt"));
        assert_eq!(proposed(&files(&["web/requirements.txt", "web/manage.py"])), None);
    }
}
