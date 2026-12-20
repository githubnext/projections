//! What a `django-schema` proposal needs of every revision's environment: it
//! imports the project, so each revision a sweep or comparison reads needs
//! Python with the project's dependencies installed. Explore proposes the
//! prepare steps that install them into `.venv` (by the project's lockfile:
//! uv, Poetry, Pipenv, or pip with its requirements or its own package), each
//! an argument list, and `inputs.python` for the interpreter there, and the
//! proposal needs them until the environment file declares a step that
//! installs Python packages. A declared step's interpreter is the virtual
//! environment it installs into, from the project's root; one explore can't
//! locate needs `inputs.python`.

mod steps;
#[cfg(test)]
mod tests;

use crate::environment::Step;
use serde_json::{Value, json};
use std::path::Path;
use steps::{creates_venv, implicit_pipenv, installs, keeps_venv, opaque, venv};

/// The interpreter of the virtual environment `venv` (from the project's root), as this platform lays it out.
pub(super) fn interpreter(venv: &str) -> String {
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
    let installing: Vec<(usize, &Step)> = steps.iter().enumerate().filter(|(_, step)| installs(&step.run)).collect();
    // Any of them may install the project's environment (another may only install tooling): the first locatable one,
    // unless a shell script explore doesn't read, which may install it, comes first.
    if let Some((venv, step)) = installing
        .iter()
        .take_while(|(_, step)| !opaque(&step.run))
        .find_map(|(at, step)| Some((venv(step, &steps[..*at], root)?, *step)))
    {
        definition["inputs"]["python"] = json!(interpreter(&venv));
        // Not blocking: Pipenv uses that `.venv` unless an environment explore can't see came first.
        if implicit_pipenv(step, root) {
            return vec![json!({"kind": "configuration", "message": format!(
                "Pipenv installs into the project's .venv because it exists, unless it already made an environment for this directory in its WORKON_HOME, which explore can't see: to be sure, set venv_in_project = true under [pipenv] in the Pipfile, or PIPENV_VENV_IN_PROJECT=1 in .env (step {})",
                step.id
            )})];
        }
        return Vec::new();
    }
    if !installing.is_empty() {
        let ids: Vec<&str> = installing.iter().map(|(_, step)| step.id.as_str()).collect();
        return vec![json!({"kind": "configuration", "blocking": true, "message": format!(
            "the prepare steps that may install Python packages ({}) install them into no virtual environment in the project explore can locate (it doesn't read a shell script): set inputs.python to the interpreter they install the project's for",
            ids.join(", ")
        )})];
    }
    definition["inputs"]["python"] = json!(interpreter(".venv"));
    let file = format!("{}/{}", crate::project::directories()[0], crate::environment::FILE);
    let mut need = json!({"kind": "environment", "blocking": true});
    match proposed(files, root).map(|proposal| fit(proposal, &steps)) {
        Some(steps) => {
            let list = Value::from(steps.clone());
            need["message"] = json!(format!(
                "it imports the project, so every revision a sweep or comparison reads needs Python with the project's dependencies, and no prepare step installs them: add to {file}'s prepare, which runs in each revision's workspace (with --trust), steps such as {list}"
            ));
            // `prepare` holds the step when one is enough; `steps` lists them all, in order.
            if let [step] = steps.as_slice() {
                need["prepare"] = step.clone();
            }
            need["steps"] = list;
        }
        None => {
            need["message"] = json!(format!(
                "it imports the project, so every revision a sweep or comparison reads needs Python with the project's dependencies, and no prepare step installs them: add one to {file} that installs them into .venv, which runs in each revision's workspace (with --trust)"
            ));
        }
    }
    vec![need]
}

/// The program that creates the project's `.venv`, and that environment's interpreter, as this platform names them.
fn python() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("python", ".venv\\Scripts\\python.exe")
    } else {
        ("python3", ".venv/bin/python")
    }
}

/// The prepare steps that install the project's dependencies into `.venv`, in order, by the files among `files` that
/// pin them; none when the project's root has no Python dependency manifest, or its Poetry or Pipenv settings (in the
/// repository at `root`) move where that tool installs. Each is an argument list, run directly
/// (`.decisions/0033-no-shell-string-parsing.md`): an installer that picks its own environment (Poetry, Pipenv) runs
/// after a step that creates `.venv`, which each uses when it's there.
fn proposed(files: &[String], root: &Path) -> Option<Vec<Value>> {
    let has = |file: &str| files.iter().any(|listed| listed == file);
    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<String>>();
    let (creator, interpreter) = python();
    if has("uv.lock") {
        let key = vec!["uv.lock".into(), "pyproject.toml".into()];
        return Some(steps(None, words(&["uv", "sync", "--frozen"]), key));
    }
    let (install, key): (Vec<String>, Vec<String>) = if has("poetry.lock") {
        if !keeps_venv("poetry", root, crate::project::prefix()) {
            return None;
        }
        // A src-layout package isn't importable from the project's root, so Poetry installs it; a flat project is
        // (and may be no package at all, which Poetry refuses to install).
        let install = if packaged(files) {
            words(&["poetry", "install", "--no-interaction"])
        } else {
            words(&["poetry", "install", "--no-root", "--no-interaction"])
        };
        (install, vec!["poetry.lock".into(), "pyproject.toml".into(), "poetry.toml".into()])
    } else if has("Pipfile.lock") {
        if !keeps_venv("pipenv", root, crate::project::prefix()) {
            return None;
        }
        // Pipenv's own settings, in the `Pipfile` and the `.env` it loads, decide where it installs.
        (
            words(&["pipenv", "sync"]),
            vec!["Pipfile.lock".into(), "Pipfile".into(), ".env".into()],
        )
    } else if let Some(requirements) = requirements(files) {
        (
            words(&[interpreter, "-m", "pip", "install", "-r", requirements]),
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
        (words(&[interpreter, "-m", "pip", "install", "-e", "."]), manifests)
    };
    Some(steps(Some(words(&[creator, "-m", "venv", ".venv"])), install, key))
}

/// The steps that run `install`, after `create` when it needs `.venv` created first, each keyed on `key` and run in a
/// nested project's directory; keys are repository-relative.
fn steps(create: Option<Vec<String>>, install: Vec<String>, key: Vec<String>) -> Vec<Value> {
    let prefix = crate::project::prefix();
    let key: Vec<String> = match prefix {
        "" => key,
        prefix => key.into_iter().map(|file| format!("{prefix}/{file}")).collect(),
    };
    let ids = create.iter().map(|run| ("venv", run)).chain(std::iter::once(("python", &install)));
    ids.map(|(id, run)| {
        let mut step = json!({"id": id, "run": run, "key": key});
        if !prefix.is_empty() {
            step["directory"] = json!(prefix);
        }
        step
    })
    .collect()
}

/// The proposed steps as they join the `declared` ones: without the step that creates `.venv` when a declared one
/// already does in the project's directory, and with IDs none of them has.
fn fit(mut proposal: Vec<Value>, declared: &[Step]) -> Vec<Value> {
    let prefix = crate::project::prefix();
    if proposal.len() > 1 && declared.iter().any(|step| creates_venv(step, prefix)) {
        proposal.remove(0);
    }
    let mut taken: Vec<String> = declared.iter().map(|step| step.id.clone()).collect();
    for step in &mut proposal {
        let base = step["id"].as_str().unwrap_or_default().to_owned();
        let id = std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}-{n}")))
            .find(|id| !taken.contains(id))
            .unwrap_or(base);
        step["id"] = json!(id);
        taken.push(id);
    }
    proposal
}

/// Whether the project lays its package out under `src/`: a `src/<package>/__init__.py` among `files`.
fn packaged(files: &[String]) -> bool {
    files.iter().any(|file| {
        file.strip_prefix("src/")
            .and_then(|rest| rest.strip_suffix("/__init__.py"))
            .is_some_and(|package| !package.is_empty() && !package.contains('/'))
    })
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
