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
