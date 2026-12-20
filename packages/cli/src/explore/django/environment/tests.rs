use super::steps::{installs, venv};
use super::*;
use std::path::Path;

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

/// The steps proposed for a project with `files` and no settings of its own.
fn propose(files: &[String]) -> Option<Vec<Value>> {
    proposed(files, tempfile::tempdir().unwrap().path())
}

/// The virtual environment `step` installs into, with no step before it.
fn located(step: &Step) -> Option<String> {
    venv(step, &[], Path::new(""))
}

#[test]
fn a_step_s_virtual_environment_is_where_it_installs_from_the_project_s_root() {
    assert_eq!(located(&step(&["uv", "sync", "--frozen"], ".")).as_deref(), Some(".venv"));
    assert_eq!(located(&step(&["uv", "sync"], "tools")).as_deref(), Some("tools/.venv"));
    assert_eq!(located(&step(&["uv.exe", "sync"], "")).as_deref(), Some(".venv"));
    // A venv's own pip, or its Python running pip, installs there; Windows paths too.
    let pip = ["env/bin/pip", "install", "-r", "requirements.txt"];
    assert_eq!(located(&step(&pip, "")).as_deref(), Some("env"));
    let python = ["env/bin/python", "-m", "pip", "install", "-r", "requirements.txt"];
    assert_eq!(located(&step(&python, "")).as_deref(), Some("env"));
    let windows = [".venv\\Scripts\\pip.exe", "install", "-r", "requirements.txt"];
    assert_eq!(located(&step(&windows, "")).as_deref(), Some(".venv"));
    // One outside the project's checkout, or above the step's directory, isn't one explore can point to.
    let absolute = ["/tmp/env/bin/pip", "install", "-r", "requirements.txt"];
    assert_eq!(located(&step(&absolute, "")), None);
    assert_eq!(located(&step(&["../env/bin/pip", "install", "-e", "."], "")), None);
    // An installer that picks its own location, or one on `PATH`, can't be located, and creating a venv installs nothing.
    assert_eq!(located(&step(&["poetry", "install"], "")), None);
    assert_eq!(located(&step(&["pip", "install", "-r", "requirements.txt"], "")), None);
    assert_eq!(located(&step(&["uv", "pip", "install", "-r", "requirements.txt"], "")), None);
    assert_eq!(located(&step(&["python3", "-m", "venv", ".venv"], "")), None);
    // pip told to install elsewhere.
    let target = [".venv/bin/pip", "install", "--target", "vendor", "-r", "requirements.txt"];
    assert_eq!(located(&step(&target, "")), None);
    let other = ["env/bin/pip", "--python=other/bin/python", "install", "-r", "requirements.txt"];
    assert_eq!(located(&step(&other, "")), None);
    // A setting passed in from outside, or an environment activated there, can't be told.
    let mut passed = step(&["uv", "sync"], "");
    passed.environment = vec!["UV_PROJECT_ENVIRONMENT".into()];
    assert_eq!(located(&passed), None);
    let mut passed = step(&[".venv/bin/pip", "install", "-r", "requirements.txt"], "");
    passed.environment = vec!["PIP_TARGET".into()];
    assert_eq!(located(&passed), None);
    assert_eq!(located(&step(&["uv", "sync", "--active"], "")), None);
    // Nor can one an option or the tool itself picks.
    for command in [
        &["uv", "sync", "--directory", "web"][..],
        &["pipenv", "sync"],
        &["pipenv", "install", "--system"],
    ] {
        assert_eq!(located(&step(command, "")), None, "{command:?}");
    }
    // A leading `NAME=value` is the step's program, not an assignment: no shell runs it.
    for command in [
        &["UV_PROJECT_ENVIRONMENT=env", "uv", "sync"][..],
        &["POETRY_VIRTUALENVS_IN_PROJECT=true", "poetry", "install"],
    ] {
        assert!(!installs(&run(command)), "{command:?}");
        assert_eq!(located(&step(command, "")), None, "{command:?}");
    }
    let expected = if cfg!(windows) {
        "./tools/.venv/Scripts/python.exe"
    } else {
        "./tools/.venv/bin/python"
    };
    assert_eq!(interpreter("tools/.venv"), expected);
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
        assert_eq!(located(&step(&words, "")), None, "{script:?}");
    }
    // So the proposal asks for the interpreter instead of proposing a step of its own.
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join(".github/projections")).unwrap();
    let proposal = |prepare: Value| {
        let environment = json!({"format": "projections.environment", "version": 0, "prepare": prepare});
        std::fs::write(root.path().join(".github/projections/environment.json"), environment.to_string()).unwrap();
        let mut definition = json!({"inputs": {}});
        let needs = prepare_needs(&mut definition, root.path());
        (definition["inputs"]["python"].clone(), needs)
    };
    let (python, needs) = proposal(json!([
        {"id": "windows", "run": ["cmd", "/c", "python -m venv .venv"], "key": ["requirements.txt"]},
        {"id": "unix", "run": ["sh", "-c", "python3 -m venv venv"], "key": ["requirements.txt"]}]));
    assert!(python.is_null(), "{python}");
    assert_eq!(needs.len(), 1, "{needs:?}");
    assert_eq!(needs[0]["kind"], "configuration");
    let message = needs[0]["message"].as_str().unwrap();
    assert!(
        message.contains("(windows, unix)") && message.contains("set inputs.python"),
        "{message}"
    );
    // A script may install the project's environment, so a step after it that explore locates may only install tooling.
    let (python, needs) = proposal(json!([
        {"id": "deps", "run": ["sh", "-c", ".venv/bin/pip install -r requirements.txt"], "key": ["requirements.txt"]},
        {"id": "tooling", "run": ["tooling/bin/pip", "install", "ruff"], "key": ["requirements.txt"]}]));
    assert!(python.is_null(), "{python}");
    assert_eq!(needs[0]["kind"], "configuration", "{needs:?}");
    // One before it is still the first locatable one.
    let (python, needs) = proposal(json!([
        {"id": "deps", "run": ["uv", "sync"], "key": ["uv.lock"]},
        {"id": "web", "run": ["sh", "-c", "npm ci"], "key": ["package-lock.json"]}]));
    assert_eq!(python, json!(interpreter(".venv")));
    assert!(needs.is_empty(), "{needs:?}");
}

/// The environment `prepare` needs for a project with a `requirements.txt`, setting the definition's inputs.
fn prepare_needs(definition: &mut Value, root: &std::path::Path) -> Vec<Value> {
    prepare(definition, root, &["requirements.txt".to_owned()])
}

#[test]
fn proposed_steps_key_every_file_that_pins_the_dependencies() {
    let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
    let steps = propose(&files(&["requirements.txt", "requirements/dev.txt"])).unwrap();
    for step in &steps {
        assert_eq!(step["key"], json!(["requirements*.txt", "requirements/**", "constraints*.txt"]));
    }
    assert_eq!(
        steps[1]["run"].as_array().unwrap()[3..],
        [json!("install"), json!("-r"), json!("requirements.txt")]
    );
    assert_eq!(propose(&files(&["web/requirements.txt", "web/manage.py"])), None);
    // Poetry installs a src-layout library itself, and only the dependencies of a flat project.
    let poetry = |names: &[&str]| propose(&files(names)).unwrap()[1]["run"].clone();
    assert_eq!(
        poetry(&["poetry.lock", "pyproject.toml", "mysite/settings.py"]),
        json!(["poetry", "install", "--no-root", "--no-interaction"])
    );
    assert_eq!(
        poetry(&["poetry.lock", "pyproject.toml", "src/mylib/__init__.py"]),
        json!(["poetry", "install", "--no-interaction"])
    );
}

/// The files of a project each proposal is for: its manifests and a settings module.
const PROJECTS: [&[&str]; 5] = [
    &["uv.lock", "pyproject.toml", "mysite/settings.py"],
    &["poetry.lock", "pyproject.toml", "mysite/settings.py"],
    &["Pipfile", "Pipfile.lock", "mysite/settings.py"],
    &["requirements.txt", "mysite/settings.py"],
    &["setup.py", "mysite/settings.py"],
];

#[test]
fn proposed_steps_are_argument_lists_run_directly_in_order() {
    let (python, venv) = if cfg!(windows) {
        ("python", ".venv\\Scripts\\python.exe")
    } else {
        ("python3", ".venv/bin/python")
    };
    let create = json!([python, "-m", "venv", ".venv"]);
    let expected = [
        json!([["uv", "sync", "--frozen"]]),
        json!([create, ["poetry", "install", "--no-root", "--no-interaction"]]),
        json!([create, ["pipenv", "sync"]]),
        json!([create, [venv, "-m", "pip", "install", "-r", "requirements.txt"]]),
        json!([create, [venv, "-m", "pip", "install", "-e", "."]]),
    ];
    for (files, expected) in PROJECTS.into_iter().zip(expected) {
        let steps = propose(&run(files)).unwrap();
        let runs: Vec<&Value> = steps.iter().map(|step| &step["run"]).collect();
        assert_eq!(json!(runs), expected, "{files:?}");
        // No step runs a shell, so none sets a variable inline: each is a program and its arguments.
        for step in &steps {
            let program = step["run"][0].as_str().unwrap();
            assert!(!["sh", "bash", "cmd"].contains(&program) && !program.contains('='), "{step}");
            assert!(
                step["run"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|word| !word.as_str().unwrap().contains(' ')),
                "{step}"
            );
        }
    }
}

#[test]
fn what_explore_proposes_once_declared_locates_the_interpreter() {
    for files in PROJECTS {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let files = run(files);
        let mut definition = json!({"inputs": {}});
        let needs = prepare(&mut definition, root, &files);
        let [need] = needs.as_slice() else { panic!("{needs:?}") };
        assert_eq!(need["kind"], "environment", "{files:?}");
        // Declared as proposed, the steps meet the need, and explore locates the interpreter they install into.
        std::fs::create_dir_all(root.join(".github/projections")).unwrap();
        let environment = json!({"format": "projections.environment", "version": 0, "prepare": need["steps"]});
        std::fs::write(root.join(".github/projections/environment.json"), environment.to_string()).unwrap();
        let mut definition = json!({"inputs": {}});
        let needs = prepare(&mut definition, root, &files);
        assert!(needs.iter().all(|need| need["blocking"] != true), "{files:?}: {needs:?}");
        assert_eq!(definition["inputs"]["python"], json!(interpreter(".venv")), "{files:?}");
        // Pipenv without a setting of its own may reuse an environment in its WORKON_HOME, so a note says how to be sure.
        let noted: Vec<&str> = needs.iter().filter_map(|need| need["message"].as_str()).collect();
        if files.contains(&"Pipfile".to_owned()) {
            assert!(matches!(noted.as_slice(), [note] if note.contains("WORKON_HOME")), "{needs:?}");
            std::fs::write(root.join("Pipfile"), "[pipenv]\nvenv_in_project = true\n").unwrap();
            let needs = prepare(&mut json!({"inputs": {}}), root, &files);
            assert!(needs.is_empty(), "{needs:?}");
        } else {
            assert!(noted.is_empty(), "{files:?}: {needs:?}");
        }
    }
}

#[test]
fn poetry_and_pipenv_install_into_the_project_s_venv_an_earlier_step_created() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    for file in ["pyproject.toml", "Pipfile", "web/pyproject.toml"] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), "").unwrap();
    }
    let create = step(&["python3", "-m", "venv", ".venv"], "");
    let at = |run: &[&str], earlier: &[Step]| venv(&step(run, ""), earlier, root);
    let poetry = ["poetry", "install", "--no-root"];
    assert_eq!(at(&poetry, std::slice::from_ref(&create)).as_deref(), Some(".venv"));
    assert_eq!(at(&["pipenv", "sync"], std::slice::from_ref(&create)).as_deref(), Some(".venv"));
    let windows = step(&["py", "-3", "-m", "venv", "--prompt", "site", ".venv"], "");
    assert_eq!(at(&poetry, &[windows]).as_deref(), Some(".venv"));
    let nested = [step(&["python3", "-m", "venv", ".venv"], "web")];
    assert_eq!(venv(&step(&poetry, "web"), &nested, root).as_deref(), Some("web/.venv"));
    // Without it, each picks an environment of its own.
    assert_eq!(at(&poetry, &[]), None);
    // A venv elsewhere, or several, isn't the project's.
    for other in [
        step(&["python3", "-m", "venv", "env"], ""),
        step(&["python3", "-m", "venv", ".venv", "other"], ""),
        step(&["python3", "-m", "venv", ".venv"], "web"),
        step(&["sh", "-c", "python3 -m venv .venv"], ""),
    ] {
        assert_eq!(at(&poetry, std::slice::from_ref(&other)), None, "{:?}", other.run);
    }
    // An option that moves the project or installs outside an environment, or a step with no manifest beside it.
    let earlier = std::slice::from_ref(&create);
    assert_eq!(at(&["poetry", "install", "--directory=web"], earlier), None);
    assert_eq!(at(&["pipenv", "install", "--system"], earlier), None);
    assert_eq!(
        venv(
            &step(&["pipenv", "sync"], "web"),
            &[step(&["python3", "-m", "venv", ".venv"], "web")],
            root
        ),
        None
    );
    let mut passed = step(&["pipenv", "sync"], "");
    passed.environment = vec!["PIPENV_PIPFILE".into()];
    assert_eq!(venv(&passed, earlier, root), None);
    let mut passed = step(&["pipenv", "sync"], "");
    passed.environment = vec!["PIPENV_DOTENV_LOCATION".into()];
    assert_eq!(venv(&passed, earlier, root), None);
    // Only `-m venv` itself creates one, after the `py` launcher's version at most, with options that still create one.
    for not in [
        &["python3", "-c", "pass", "-m", "venv", ".venv"][..],
        &["python3", "-m", "venv", "--help", ".venv"],
        &["python3", "-m", "venv", "--without-pip", ".venv"],
        &["python3", "-m", "venv", ".venv", "--prompt"],
    ] {
        assert_eq!(at(&poetry, &[step(not, "")]), None, "{not:?}");
    }
    for created in [
        &["python3", "-m", "venv", "--upgrade-deps", ".venv"][..],
        &["python3", "-m", "venv", "--prompt=site", ".venv"],
    ] {
        assert_eq!(at(&poetry, &[step(created, "")]).as_deref(), Some(".venv"), "{created:?}");
    }
    assert_eq!(at(&poetry, &[step(&["python3", "-m", "venv", "--clear=1", ".venv"], "")]), None);
    // The project's own settings may say to install elsewhere: Poetry's `poetry.toml`, and the `.env` Pipenv loads.
    std::fs::write(root.join("poetry.toml"), "[virtualenvs]\nprefer-active-python = true\n").unwrap();
    assert_eq!(at(&poetry, earlier).as_deref(), Some(".venv"));
    std::fs::write(root.join("poetry.toml"), "[virtualenvs]\nin-project = false\n").unwrap();
    assert_eq!(at(&poetry, earlier), None);
    assert_eq!(proposed(&run(&["poetry.lock", "pyproject.toml"]), root), None);
    // A `.env` read by its assignments: a comment, or keeping the environment in the project, moves nothing.
    std::fs::write(
        root.join(".env"),
        "# PIPENV_VENV_IN_PROJECT is optional\nexport PIPENV_VENV_IN_PROJECT=\"1\"\n",
    )
    .unwrap();
    assert_eq!(at(&["pipenv", "sync"], earlier).as_deref(), Some(".venv"));
    std::fs::write(root.join(".env"), "PIPENV_VENV_IN_PROJECT=1 # keep it local\n").unwrap();
    assert_eq!(at(&["pipenv", "sync"], earlier).as_deref(), Some(".venv"));
    for moved in [
        "DEBUG=1\nPIPENV_VENV_IN_PROJECT=0\n",
        "export\tPIPENV_VENV_IN_PROJECT=0\n",
        "'PIPENV_PIPFILE'=other/Pipfile\n",
    ] {
        std::fs::write(root.join(".env"), moved).unwrap();
        assert_eq!(at(&["pipenv", "sync"], earlier), None, "{moved:?}");
    }
    assert_eq!(proposed(&run(&["Pipfile", "Pipfile.lock"]), root), None);
    std::fs::remove_file(root.join(".env")).unwrap();
    std::fs::write(root.join("Pipfile"), "[pipenv]\nventing = 1\nvenv_in_project = false\n").unwrap();
    assert_eq!(at(&["pipenv", "sync"], earlier), None);
    std::fs::write(root.join("Pipfile"), "[pipenv]\nvenv_in_project = true\n").unwrap();
    assert_eq!(at(&["pipenv", "sync"], earlier).as_deref(), Some(".venv"));
    // Pipenv's order: `PIPENV_VENV_IN_PROJECT`, then `PIPENV_NO_VENV_IN_PROJECT`, from `.env`, then the `Pipfile`.
    // A `.env` may be local, so its opting in never overrides the Pipfile's opting out; one Pipenv expands is unknown.
    for (pipfile, dotenv, expected) in [
        ("false", "PIPENV_VENV_IN_PROJECT=1\nPIPENV_NO_VENV_IN_PROJECT=1\n", None),
        ("false", "PIPENV_NO_VENV_IN_PROJECT=0\n", None),
        ("true", "PIPENV_VENV_IN_PROJECT=1\nPIPENV_NO_VENV_IN_PROJECT=1\n", Some(".venv")),
        ("true", "PIPENV_NO_VENV_IN_PROJECT=1\n", None),
        ("true", "PIPENV_VENV_IN_PROJECT=${USE_LOCAL}\n", None),
        ("false", "PIPENV_VENV_IN_PROJECT=maybe\n", None),
    ] {
        std::fs::write(root.join("Pipfile"), format!("[pipenv]\nvenv_in_project = {pipfile}\n")).unwrap();
        std::fs::write(root.join(".env"), dotenv).unwrap();
        assert_eq!(at(&["pipenv", "sync"], earlier).as_deref(), expected, "{pipfile} {dotenv:?}");
    }
    let mut passed = step(&["pipenv", "sync"], "");
    passed.environment = vec!["PIPENV_DONT_LOAD_ENV".into()];
    assert_eq!(venv(&passed, earlier, root), None);
    std::fs::remove_file(root.join(".env")).unwrap();
    std::fs::write(root.join("Pipfile"), "").unwrap();
    // Help, and Poetry's install of the project alone, install no dependencies.
    for none in [
        &["poetry", "install", "--help"][..],
        &["poetry", "install", "--only-root"],
        &["pipenv", "sync", "--help"],
    ] {
        assert!(!installs(&run(none)), "{none:?}");
    }
    // A dry run installs nothing, and pip options passed on may install anywhere.
    assert_eq!(at(&["poetry", "install", "--dry-run"], earlier), None);
    assert_eq!(at(&["pipenv", "sync", "--extra-pip-args=--target vendor"], earlier), None);
    // One explore can't read safely, such as a link, may say anything.
    #[cfg(unix)]
    {
        std::fs::remove_file(root.join("poetry.toml")).unwrap();
        std::fs::write(root.join("elsewhere.toml"), "").unwrap();
        std::os::unix::fs::symlink(root.join("elsewhere.toml"), root.join("poetry.toml")).unwrap();
        assert_eq!(at(&poetry, earlier), None);
    }
}

#[test]
fn proposed_steps_reuse_a_declared_venv_and_take_ids_no_declared_step_has() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    std::fs::create_dir_all(root.join(".github/projections")).unwrap();
    std::fs::write(root.join("pyproject.toml"), "").unwrap();
    let files = run(&["poetry.lock", "pyproject.toml"]);
    let declare = |steps: &Value| {
        let environment = json!({"format": "projections.environment", "version": 0, "prepare": steps});
        std::fs::write(root.join(".github/projections/environment.json"), environment.to_string()).unwrap();
        let mut definition = json!({"inputs": {}});
        let needs = prepare(&mut definition, root, &files);
        (definition, needs)
    };
    let creator = if cfg!(windows) { "python" } else { "python3" };
    let declared = json!([
        {"id": "venv", "run": [creator, "-m", "venv", ".venv"], "key": ["pyproject.toml"]},
        {"id": "python", "run": ["npm", "ci"], "key": ["package-lock.json"]}]);
    let (_, needs) = declare(&declared);
    let proposal = needs[0]["steps"].as_array().unwrap().clone();
    assert_eq!(
        proposal,
        [
            json!({"id": "python-2", "run": ["poetry", "install", "--no-root", "--no-interaction"], "key": ["poetry.lock", "pyproject.toml", "poetry.toml"]})
        ]
    );
    // Declared after them, it meets the need.
    let mut all = declared.as_array().unwrap().clone();
    all.extend(proposal);
    let (definition, needs) = declare(&Value::from(all));
    assert!(needs.is_empty(), "{needs:?}");
    assert_eq!(definition["inputs"]["python"], json!(interpreter(".venv")));
}
