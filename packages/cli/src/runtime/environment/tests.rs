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

/// A bare Python a step runs is present only as a Python 3, which the step's run needs: a Python 2 alone is missing.
#[cfg(unix)]
#[test]
fn a_python_2_alone_is_reported_missing_for_a_steps_bare_python() {
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Python 2 says its version on stderr.
    crate::test_support::write_executable(&machine.path().join("python"), "#!/bin/sh\necho 'Python 2.7.18' >&2\n");
    crate::test_support::write_executable(&machine.path().join("make"), "#!/bin/sh\n");
    let path = machine.path().as_os_str();
    assert!(!super::found_for_step("python", path, checkout.path()));
    assert!(!super::found_for_step("python3", path, checkout.path()));
    assert!(super::found_for_step("make", path, checkout.path()));
    // A Python 3 beside it counts, under either name.
    crate::test_support::write_executable(&machine.path().join("python3"), "#!/bin/sh\necho 'Python 3.12.0'\n");
    assert!(super::found_for_step("python", path, checkout.path()));
}
