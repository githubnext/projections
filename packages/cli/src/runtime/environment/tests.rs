use crate::runtime::Runner;
use serde_json::json;

/// `doctor` names a step's program missing only when it would be looked up on `PATH`: one with a directory in it, by
/// this platform's separators (the `.venv\Scripts\python.exe` explore proposes on Windows), runs from the step's.
#[test]
fn a_program_with_a_directory_in_it_is_not_reported_missing() {
    let repository = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = repository.path();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=Doctor",
                "-c",
                "user.email=doctor@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "--quiet"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "Start"]);
    let interpreter = if cfg!(windows) {
        ".venv\\Scripts\\python.exe"
    } else {
        ".venv/bin/python"
    };
    std::fs::create_dir_all(root.join(".github/projections")).unwrap();
    let environment = json!({"format": "projections.environment", "version": 0, "prepare": [
        {"id": "python", "run": [interpreter, "-m", "pip", "install", "-r", "requirements.txt"], "key": ["requirements.txt"]},
        {"id": "other", "run": ["no-such-program-anywhere"], "key": ["requirements.txt"]}]});
    std::fs::write(root.join(".github/projections/environment.json"), environment.to_string()).unwrap();
    let report = Runner::new(root.into(), false)
        .with_cache_base(cache.path())
        .environment_report()
        .unwrap();
    assert_eq!(report["missing"], json!(["no-such-program-anywhere"]), "{report}");
}

/// A bare Python launcher outside the checkout is asked its version with the step's own environment: a version
/// manager's shim that runs Python 3 only for the version a variable selects is found for a step granted that variable,
/// and missing for one that isn't.
#[cfg(unix)]
#[test]
fn a_python_launcher_is_asked_with_the_variables_its_step_is_granted() {
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Only `python`, so the step's `python3` is found only by asking it ([`crate::python::find_trusted_on`]).
    crate::test_support::write_executable(
        &machine.path().join("python"),
        "#!/bin/sh\n[ \"$PYENV_VERSION\" = 3 ] && echo Python 3.12.0\n",
    );
    // An installed version 3, outside the checkout, as the probe places what `PYENV_VERSION` selects.
    let pyenv = machine.path().join("pyenv");
    std::fs::create_dir_all(pyenv.join("versions").join("3")).unwrap();
    let runner = Runner::new(checkout.path().into(), false).with_variables(std::collections::BTreeMap::from([
        ("PYENV_VERSION".to_owned(), "3".to_owned()),
        ("PYENV_ROOT".to_owned(), pyenv.to_string_lossy().into_owned()),
    ]));
    let missing = |granted: serde_json::Value| {
        let mut step = json!({"id": "python", "run": ["python3", "-m", "pip", "install", "."], "key": ["pyproject.toml"]});
        if !granted.is_null() {
            step["environment"] = granted;
        }
        let declared = json!({"format": "projections.environment", "version": 0, "prepare": [step]});
        let environment = crate::environment::parse(".github/projections/environment.json", &declared.to_string()).unwrap();
        runner
            .missing_programs(&environment, checkout.path(), machine.path().as_os_str())
            .unwrap()
    };
    assert_eq!(missing(json!(["PYENV_VERSION", "PYENV_ROOT"])), Vec::<String>::new());
    assert_eq!(missing(serde_json::Value::Null), ["python3"]);
}

/// What a step's `python` shim, which records `names`, saw of `values` when the report asked it its version, the step
/// granted every one of `names`.
#[cfg(unix)]
fn seen_by_the_probe(checkout: &std::path::Path, names: &[&str], values: &[(&str, String)]) -> String {
    seen_by_the_probe_in("/bin/sh", checkout, names, values)
}

/// [`seen_by_the_probe`], the shim a script for `shell`.
#[cfg(unix)]
fn seen_by_the_probe_in(shell: &str, checkout: &std::path::Path, names: &[&str], values: &[(&str, String)]) -> String {
    let machine = tempfile::tempdir().unwrap();
    let seen = machine.path().join("seen.txt");
    let recorded: Vec<String> = names.iter().map(|name| format!("${{{name}-unset}}")).collect();
    crate::test_support::write_executable(
        &machine.path().join("python"),
        &format!(
            "#!{shell}\necho \"{}\" > '{}'\necho Python 3.12.0\n",
            recorded.join("|"),
            seen.display()
        ),
    );
    let runner = Runner::new(checkout.into(), false)
        .with_variables(values.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect());
    let declared = json!({"format": "projections.environment", "version": 0, "prepare": [
        {"id": "python", "run": ["python3", "-m", "pip", "install", "."], "key": ["pyproject.toml"], "environment": names}]});
    let environment = crate::environment::parse(".github/projections/environment.json", &declared.to_string()).unwrap();
    let missing = runner.missing_programs(&environment, checkout, machine.path().as_os_str()).unwrap();
    assert_eq!(missing, Vec::<String>::new());
    std::fs::read_to_string(&seen).unwrap().trim_end().to_owned()
}

/// Of a step's grants, set in the user's environment, only a version manager's selector reaches the probe: a variable
/// that makes a shell, the loader or Python run code never does, nor one the allowlist doesn't name.
#[cfg(unix)]
#[test]
fn only_an_allowlisted_grant_reaches_the_probe() {
    let checkout = tempfile::tempdir().unwrap();
    let names = [
        "PYENV_VERSION",
        "BASH_ENV",
        "PYTHONPATH",
        "DYLD_INSERT_LIBRARIES",
        "PYTHONUSERBASE",
        "SHELLOPTS",
        "PYENV_ROOT",
    ];
    // Each denied grant's value is one the shim would show had it arrived: bash, which macOS runs as `/bin/sh`, sets
    // `SHELLOPTS` itself, but imports a granted `xtrace` into it, and dash shows it as it is.
    // `PYENV_VERSION` picks an installation outside the checkout, as the probe requires of what it selects.
    let pyenv = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(pyenv.path().join("versions").join("3")).unwrap();
    let root = pyenv.path().to_string_lossy().into_owned();
    let granted = |name: &str| match name {
        "PYENV_VERSION" => "3",
        "PYENV_ROOT" => root.as_str(),
        "SHELLOPTS" => "xtrace",
        _ => "leaked",
    };
    let values: Vec<(&str, String)> = names.iter().map(|name| (*name, granted(name).to_owned())).collect();
    for shell in ["/bin/sh", "/bin/bash"]
        .into_iter()
        .filter(|shell| std::path::Path::new(shell).exists())
    {
        let seen = seen_by_the_probe_in(shell, checkout.path(), &names, &values);
        let (selector, rest) = seen.split_once('|').unwrap();
        assert_eq!(selector, "3", "{shell}: {seen}");
        assert!(!rest.contains("leaked") && !rest.contains("xtrace"), "{shell}: {seen}");
    }
}

/// An allowed variable whose value, or any element of its path list, is in the repository never reaches the probe; one
/// outside it does.
#[cfg(unix)]
#[test]
fn an_allowed_grant_naming_a_path_in_the_repository_never_reaches_the_probe() {
    let (checkout, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir_all(checkout.path().join(".venv")).unwrap();
    let (inside, outside) = (checkout.path().join(".venv"), elsewhere.path().to_path_buf());
    let list = std::env::join_paths([&outside, &inside]).unwrap().into_string().unwrap();
    let names = ["VIRTUAL_ENV", "PYENV_ROOT", "MISE_DATA_DIR"];
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let values = [
        ("VIRTUAL_ENV", text(&inside)),
        ("PYENV_ROOT", text(&outside)),
        ("MISE_DATA_DIR", list),
    ];
    assert_eq!(
        seen_by_the_probe(checkout.path(), &names, &values),
        format!("unset|{}|unset", text(&outside))
    );
    let values = [("VIRTUAL_ENV", text(&outside))];
    assert_eq!(seen_by_the_probe(checkout.path(), &names[..1], &values), text(&outside));
}

/// A Python a shim runs before it answers never reads a user site, which may be linked into the checkout, whatever the
/// step grants.
#[cfg(unix)]
#[test]
fn the_probe_never_reads_a_user_site() {
    let checkout = tempfile::tempdir().unwrap();
    let values = [("PYTHONNOUSERSITE", "0".to_owned())];
    assert_eq!(seen_by_the_probe(checkout.path(), &["PYTHONNOUSERSITE"], &values), "1");
}
