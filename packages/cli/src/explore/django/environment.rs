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
use std::collections::BTreeSet;
use std::path::Path;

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
    let installing: Vec<&Step> = steps.iter().filter(|step| installs(&step.run)).collect();
    // Any of them may install the project's environment (another may only install tooling): the first locatable one.
    if let Some(venv) = installing.iter().find_map(|step| venv(step)) {
        definition["inputs"]["python"] = json!(interpreter(&venv));
        return Vec::new();
    }
    if !installing.is_empty() {
        let ids: Vec<&str> = installing.iter().map(|step| step.id.as_str()).collect();
        return vec![json!({"kind": "configuration", "blocking": true, "message": format!(
            "the prepare steps that install Python packages ({}) install them into no virtual environment in the project explore can locate: set inputs.python to the interpreter they install the project's for",
            ids.join(", ")
        )})];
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

/// Whether a prepare step's command installs Python packages: one of its commands runs an installer (uv, pip, Poetry,
/// Pipenv or PDM) with its install subcommand. A script this can't read installs them when its text names one, so its
/// need says to set `inputs.python` rather than add a step.
fn installs(run: &[String]) -> bool {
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

/// The virtual environment a prepare step installs into, from the project's root: the directory whose `pip` installs,
/// else the one `-m venv` creates, else `uv sync`'s (`.venv` or the step's `UV_PROJECT_ENVIRONMENT`), else `.venv` for
/// an in-project Poetry or Pipenv, in the step's directory. None when this can't tell: a script it can't read, or one
/// that changes directory, several environments it could be, an installer that picks its own location, or a step
/// outside the project.
fn venv(step: &Step) -> Option<String> {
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
    // A virtual environment's `pip` that installs, run as a command: `<venv>/bin/pip`, or `<venv>\Scripts\pip.exe`.
    let used: BTreeSet<String> = commands
        .iter()
        .filter(|command| installer(command))
        .filter_map(|command| command.iter().find(|word| !word.contains('=')))
        .filter_map(|word| {
            let parts: Vec<&str> = word.split(['/', '\\']).collect();
            let at = parts
                .windows(2)
                .position(|pair| matches!(pair[0], "bin" | "Scripts") && is_pip(pair[1].to_ascii_lowercase().trim_end_matches(".exe")))?;
            (at > 0).then(|| parts[..at].join("/"))
        })
        .collect();
    let syncs = commands.iter().find_map(|command| {
        program(command)
            .and_then(|(program, arguments)| (program == "uv" && arguments.first().is_some_and(|word| word == "sync")).then_some(arguments))
    });
    // `uv sync` installs into `.venv`, or where `UV_PROJECT_ENVIRONMENT` says: set in the step, it is that; passed in
    // from outside, or `--active`'s, explore can't tell.
    let synced = match syncs {
        Some(arguments) if arguments.iter().any(|word| word == "--active") => return None,
        Some(_) => match words().find_map(|word| word.strip_prefix("UV_PROJECT_ENVIRONMENT=")) {
            Some(directory) => Some(directory.to_owned()),
            None if step.environment.iter().any(|name| name == "UV_PROJECT_ENVIRONMENT") => return None,
            None => Some(".venv".to_owned()),
        },
        None => None,
    };
    let in_project = words().any(|word| matches!(word, "POETRY_VIRTUALENVS_IN_PROJECT=true" | "PIPENV_VENV_IN_PROJECT=1"));
    // The environment the packages are installed into: the one whose `pip` installs them, else the only one created;
    // none when several could be.
    let only = |names: BTreeSet<String>| (names.len() == 1).then(|| names.into_iter().next()).flatten();
    let name = if used.is_empty() {
        if created.len() > 1 {
            return None;
        }
        only(created).or(synced).or_else(|| in_project.then(|| ".venv".to_owned()))?
    } else {
        only(used)?
    };
    // One outside the step's directory (absolute, or above it) isn't found from the project's root.
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    if name.starts_with(['/', '\\']) || name.contains(':') || parts.contains(&"..") || parts.is_empty() {
        return None;
    }
    let name = parts.join("/");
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

/// A step's commands, each its words: a `cmd /c` script's as [`cmd_commands`] reads it, or as the shared reader reads
/// a `sh -c` script and any other command. None for a script this can't read.
fn commands(run: &[String]) -> Option<Vec<Vec<String>>> {
    match run {
        [program, flag, script] if program.eq_ignore_ascii_case("cmd") && flag.eq_ignore_ascii_case("/c") => cmd_commands(script),
        _ => super::super::typescript::prepare::shell::commands(run),
    }
}

/// A `cmd /c` script's commands, split at its operators (`&&`, `||`, `&`, `|`) outside double quotes, each its words
/// with their quotes removed and backslashes kept. None when it escapes, expands or redirects (`^`, `%`, `!`, `<`, `>`,
/// parentheses), or leaves a quote open.
fn cmd_commands(script: &str) -> Option<Vec<Vec<String>>> {
    let mut commands = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut quoted = false;
    for character in script.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_with(String::new);
            }
            '^' | '%' | '!' | '<' | '>' | '(' | ')' => return None,
            '&' | '|' if !quoted => {
                if let Some(done) = word.take() {
                    commands.last_mut()?.push(done);
                }
                commands.push(Vec::new());
            }
            character if character.is_whitespace() && !quoted => {
                if let Some(done) = word.take() {
                    commands.last_mut()?.push(done);
                }
            }
            character => word.get_or_insert_with(String::new).push(character),
        }
    }
    if quoted {
        return None;
    }
    if let Some(done) = word {
        commands.last_mut()?.push(done);
    }
    commands.retain(|command| !command.is_empty());
    Some(commands)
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
        // A src-layout package isn't importable from the project's root, so Poetry installs it; a flat project is
        // (and may be no package at all, which Poetry refuses to install).
        let root = if packaged(files) { "" } else { " --no-root" };
        (
            shell(
                &format!("POETRY_VIRTUALENVS_IN_PROJECT=true poetry install{root} --no-interaction"),
                &format!("set POETRY_VIRTUALENVS_IN_PROJECT=true&& poetry install{root} --no-interaction"),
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
        // Windows scripts are read too, their `set` assignments and backslashes kept.
        let windows = [
            "cmd",
            "/c",
            "python -m venv .venv && .venv\\Scripts\\pip install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&windows, "")).as_deref(), Some(".venv"));
        let poetry = ["cmd", "/c", "set POETRY_VIRTUALENVS_IN_PROJECT=true&& poetry install --no-root"];
        assert_eq!(venv(&step(&poetry, "")).as_deref(), Some(".venv"));
        // One outside the project's checkout, or above the step's directory, isn't one explore can point to.
        let absolute = [
            "sh",
            "-c",
            "python3 -m venv /tmp/env && /tmp/env/bin/pip install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&absolute, "")), None);
        assert_eq!(venv(&step(&["sh", "-c", "python3 -m venv ../env"], "")), None);
        // A script that changes directory, or an installer that picks its own location, can't be located.
        assert_eq!(venv(&step(&["sh", "-c", "cd web && uv sync"], "")), None);
        assert_eq!(venv(&step(&["poetry", "install"], "")), None);
        // An option's value isn't the destination, and quotes aren't part of the name.
        let prompt = [
            "sh",
            "-c",
            "python3 -m venv --prompt django .venv && .venv/bin/pip install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&prompt, "")).as_deref(), Some(".venv"));
        let quoted = [
            "cmd",
            "/c",
            "python -m venv \".venv\" && \".venv\\Scripts\\pip.exe\" install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&quoted, "")).as_deref(), Some(".venv"));
        assert_eq!(venv(&step(&["cmd", "/c", "python -m venv %VENV%"], "")), None);
        // The environment pip installs into, not another created beside it; several and none installing are ambiguous.
        let tooling = [
            "sh",
            "-c",
            "python3 -m venv tooling && python3 -m venv .venv && .venv/bin/pip install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&tooling, "")).as_deref(), Some(".venv"));
        let ambiguous = [
            "sh",
            "-c",
            "python3 -m venv tooling && python3 -m venv .venv && uv pip install -r requirements.txt",
        ];
        assert_eq!(venv(&step(&ambiguous, "")), None);
        assert_eq!(venv(&step(&["uv.exe", "sync"], "")).as_deref(), Some(".venv"));
        // uv's environment override, set in the step, is where it installs; passed in from outside, it can't be told.
        let overridden = ["sh", "-c", "UV_PROJECT_ENVIRONMENT=env uv sync --frozen"];
        assert_eq!(venv(&step(&overridden, "")).as_deref(), Some("env"));
        let mut passed = step(&["uv", "sync"], "");
        passed.environment = vec!["UV_PROJECT_ENVIRONMENT".into()];
        assert_eq!(venv(&passed), None);
        assert_eq!(venv(&step(&["uv", "sync", "--active"], "")), None);
        let expected = if cfg!(windows) {
            "./tools/.venv/Scripts/python.exe"
        } else {
            "./tools/.venv/bin/python"
        };
        assert_eq!(interpreter("tools/.venv"), expected);
    }

    #[test]
    fn a_step_installs_packages_when_a_command_runs_an_installer() {
        let run = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        for installing in [
            run(&["uv", "sync", "--frozen"]),
            run(&["sh", "-c", "python3 -m venv .venv && .venv/bin/pip3 install -r requirements.txt"]),
            run(&[
                "cmd",
                "/c",
                "python -m venv .venv && .venv\\Scripts\\pip.exe install -r requirements.txt",
            ]),
            run(&["sh", "-c", "python -m pip install --upgrade pip && uv pip install -e ."]),
            run(&["sh", "-c", "PIPENV_VENV_IN_PROJECT=1 pipenv sync"]),
            run(&["cmd", "/c", "set POETRY_VIRTUALENVS_IN_PROJECT=true&& poetry install --no-root"]),
        ] {
            assert!(installs(&installing), "{installing:?}");
        }
        // Installer text in another command's arguments installs nothing.
        assert!(!installs(&run(&[
            "sh",
            "-c",
            "python3 -m venv .venv && echo 'pip install -r requirements.txt'"
        ])));
        assert!(!installs(&run(&["pip", "list"])));
    }

    #[test]
    fn proposed_steps_key_every_file_that_pins_the_dependencies() {
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let step = proposed(&files(&["requirements.txt", "requirements/dev.txt"])).unwrap();
        assert_eq!(step["key"], json!(["requirements*.txt", "requirements/**", "constraints*.txt"]));
        assert!(step["run"][2].as_str().unwrap().ends_with("install -r requirements.txt"));
        assert_eq!(proposed(&files(&["web/requirements.txt", "web/manage.py"])), None);
        // Poetry installs a src-layout library itself, and only the dependencies of a flat project.
        let poetry = |names: &[&str]| proposed(&files(names)).unwrap()["run"][2].as_str().unwrap().to_owned();
        assert!(poetry(&["poetry.lock", "pyproject.toml", "mysite/settings.py"]).contains("--no-root"));
        assert!(!poetry(&["poetry.lock", "pyproject.toml", "src/mylib/__init__.py"]).contains("--no-root"));
    }
}
