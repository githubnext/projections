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
    let runner = Runner::new(checkout.path().into(), false)
        .with_variables(std::collections::BTreeMap::from([("PYENV_VERSION".to_owned(), "3".to_owned())]));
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
    assert_eq!(missing(json!(["PYENV_VERSION"])), Vec::<String>::new());
    assert_eq!(missing(serde_json::Value::Null), ["python3"]);
}

/// A variable that makes a shell, the loader or Python run code never reaches the probe, though the step declares it and
/// the user's environment sets it, while a version manager's selector does.
#[cfg(unix)]
#[test]
fn a_denied_variable_never_reaches_the_probe_while_a_selector_does() {
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let seen = machine.path().join("seen.txt");
    crate::test_support::write_executable(
        &machine.path().join("python"),
        &format!(
            "#!/bin/sh\necho \"$PYENV_VERSION|${{BASH_ENV-unset}}|${{PYTHONPATH-unset}}|${{DYLD_INSERT_LIBRARIES-unset}}\" > '{}'\necho Python 3.12.0\n",
            seen.display()
        ),
    );
    let granted = ["PYENV_VERSION", "BASH_ENV", "PYTHONPATH", "DYLD_INSERT_LIBRARIES"];
    let runner = Runner::new(checkout.path().into(), false)
        .with_variables(granted.iter().map(|name| ((*name).to_owned(), "/nonexistent".to_owned())).collect());
    let declared = json!({"format": "projections.environment", "version": 0, "prepare": [
        {"id": "python", "run": ["python3", "-m", "pip", "install", "."], "key": ["pyproject.toml"], "environment": granted}]});
    let environment = crate::environment::parse(".github/projections/environment.json", &declared.to_string()).unwrap();
    let missing = runner
        .missing_programs(&environment, checkout.path(), machine.path().as_os_str())
        .unwrap();
    assert_eq!(missing, Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "/nonexistent|unset|unset|unset\n");
}
