use super::steps::{installs, venv};
use super::*;

/// A repository root with no `poetry.toml` anywhere.
fn nowhere() -> &'static std::path::Path {
    std::path::Path::new("/nonexistent-repository")
}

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

fn run(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_step_s_virtual_environment_is_where_it_installs_from_the_project_s_root() {
    assert_eq!(venv(&step(&["uv", "sync", "--frozen"], "."), nowhere()).as_deref(), Some(".venv"));
    assert_eq!(venv(&step(&["uv", "sync"], "tools"), nowhere()).as_deref(), Some("tools/.venv"));
    assert_eq!(venv(&step(&["uv.exe", "sync"], ""), nowhere()).as_deref(), Some(".venv"));
    // A venv's own pip, or its Python running pip, installs there; Windows paths too.
    let pip = ["env/bin/pip", "install", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&pip, ""), nowhere()).as_deref(), Some("env"));
    let python = ["env/bin/python", "-m", "pip", "install", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&python, ""), nowhere()).as_deref(), Some("env"));
    let windows = [".venv\\Scripts\\pip.exe", "install", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&windows, ""), nowhere()).as_deref(), Some(".venv"));
    // One outside the project's checkout, or above the step's directory, isn't one explore can point to.
    let absolute = ["/tmp/env/bin/pip", "install", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&absolute, ""), nowhere()), None);
    assert_eq!(venv(&step(&["../env/bin/pip", "install", "-e", "."], ""), nowhere()), None);
    // An installer that picks its own location, or one on `PATH`, can't be located, and creating a venv installs nothing.
    assert_eq!(venv(&step(&["poetry", "install"], ""), nowhere()), None);
    assert_eq!(venv(&step(&["pip", "install", "-r", "requirements.txt"], ""), nowhere()), None);
    assert_eq!(
        venv(&step(&["uv", "pip", "install", "-r", "requirements.txt"], ""), nowhere()),
        None
    );
    assert_eq!(venv(&step(&["python3", "-m", "venv", ".venv"], ""), nowhere()), None);
    // pip told to install elsewhere.
    let target = [".venv/bin/pip", "install", "--target", "vendor", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&target, ""), nowhere()), None);
    let other = ["env/bin/pip", "--python=other/bin/python", "install", "-r", "requirements.txt"];
    assert_eq!(venv(&step(&other, ""), nowhere()), None);
    // A setting passed in from outside, or an environment activated there, can't be told.
    let mut passed = step(&["uv", "sync"], "");
    passed.environment = vec!["UV_PROJECT_ENVIRONMENT".into()];
    assert_eq!(venv(&passed, nowhere()), None);
    let mut passed = step(&[".venv/bin/pip", "install", "-r", "requirements.txt"], "");
    passed.environment = vec!["PIP_TARGET".into()];
    assert_eq!(venv(&passed, nowhere()), None);
    assert_eq!(venv(&step(&["uv", "sync", "--active"], ""), nowhere()), None);
    let expected = if cfg!(windows) {
        "./tools/.venv/Scripts/python.exe"
    } else {
        "./tools/.venv/bin/python"
    };
    assert_eq!(interpreter("tools/.venv"), expected);
}

#[test]
fn an_environment_a_setting_or_option_may_move_stays_unlocated() {
    for command in [
        &["VIRTUAL_ENV=env", "uv", "pip", "install", "-r", "requirements.txt"][..],
        &["POETRY_VIRTUALENVS_IN_PROJECT=false", "poetry", "install"],
        &["uv", "sync", "--directory", "web"],
        &["poetry", "install", "-C", "web"],
        &["pipenv", "install", "--system"],
    ] {
        assert_eq!(venv(&step(command, ""), nowhere()), None, "{command:?}");
    }
    // A `poetry.toml` beside the step's project, or above it, may keep Poetry from creating any environment
    // (`virtualenvs.create = false`) whatever its in-project switch says, or from the `.venv` it finds.
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("web")).unwrap();
    std::fs::write(root.path().join("web/poetry.toml"), "[virtualenvs]\ncreate = false\n").unwrap();
    let poetry = ["POETRY_VIRTUALENVS_IN_PROJECT=true", "poetry", "install"];
    assert_eq!(venv(&step(&poetry, "web"), root.path()), None);
    assert_eq!(venv(&step(&poetry, "web/app"), root.path()), None, "below it");
    assert_eq!(venv(&step(&poetry, "api"), root.path()).as_deref(), Some("api/.venv"), "beside it");
}

#[test]
fn a_step_installs_packages_when_its_command_runs_an_installer() {
    for installing in [
        run(&["uv", "sync", "--frozen"]),
        run(&[".venv/bin/pip3", "install", "-r", "requirements.txt"]),
        run(&[".venv\\Scripts\\pip.exe", "install", "-r", "requirements.txt"]),
        run(&["python", "-m", "pip", "install", "--upgrade", "pip"]),
        run(&["uv", "pip", "install", "-e", "."]),
        run(&["pipenv", "sync"]),
        run(&["poetry", "install", "--no-root"]),
    ] {
        assert!(installs(&installing), "{installing:?}");
    }
    // Installer text in another program's arguments installs nothing.
    assert!(!installs(&run(&["echo", "pip install -r requirements.txt"])));
    assert!(!installs(&run(&["pip", "list"])));
    assert!(!installs(&run(&["python3", "-m", "venv", ".venv"])));
}

#[test]
fn a_step_that_runs_a_shell_script_is_opaque_so_it_asks_for_inputs_python() {
    // Explore doesn't read a script: it may install Python packages, anywhere.
    for script in [
        run(&["cmd", "/c", "python -m venv .venv"]),
        run(&["sh", "-c", "python3 -m venv venv"]),
        run(&["sh", "-c", "python3 -m venv .venv && .venv/bin/pip install -r requirements.txt"]),
        run(&["bash", "-lc", "uv sync --frozen"]),
        run(&[
            "C:\\Windows\\System32\\cmd.exe",
            "/C",
            "python -m venv .venv && .venv\\Scripts\\pip install -r requirements.txt",
        ]),
    ] {
        assert!(installs(&script), "{script:?}");
        let words: Vec<&str> = script.iter().map(String::as_str).collect();
        assert_eq!(venv(&step(&words, ""), nowhere()), None, "{script:?}");
    }
    // So the proposal asks for the interpreter instead of proposing a step of its own.
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join(".github/projections")).unwrap();
    std::fs::write(
        root.path().join(".github/projections/environment.json"),
        r#"{"format": "projections.environment", "version": 0, "prepare": [
            {"id": "windows", "run": ["cmd", "/c", "python -m venv .venv"], "key": ["requirements.txt"]},
            {"id": "unix", "run": ["sh", "-c", "python3 -m venv venv"], "key": ["requirements.txt"]}]}"#,
    )
    .unwrap();
    let mut definition = json!({"inputs": {}});
    let needs = prepare(&mut definition, root.path(), &["requirements.txt".to_owned()]);
    assert_eq!(needs.len(), 1, "{needs:?}");
    assert_eq!(needs[0]["kind"], "configuration");
    let message = needs[0]["message"].as_str().unwrap();
    assert!(
        message.contains("(windows, unix)") && message.contains("set inputs.python"),
        "{message}"
    );
    assert!(definition["inputs"]["python"].is_null(), "{definition}");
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
