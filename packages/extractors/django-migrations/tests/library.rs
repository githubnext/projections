//! The `projections_django.migrations` library's own tests (`packages/extractors/sdk-python/django/tests/test_migrations*.py`),
//! its extension conformance test among them, run with Python 3 and the Python SDK and the library on `PYTHONPATH`. And
//! the programs the built-in declares it runs.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use std::path::Path;
use std::process::Command;

#[test]
fn the_librarys_own_tests_pass() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-python/django");
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cli/python");
    let path = std::env::join_paths([sdk, library.clone()]).unwrap();
    let output = Command::new("python3")
        .args(["-m", "unittest", "discover", "-s", "tests", "-p", "test_migrations*.py"])
        .current_dir(&library)
        .env_clear()
        // Windows' Python needs SystemRoot to start the program a test runs.
        .envs(
            ["PATH", "SystemRoot"]
                .into_iter()
                .filter_map(|name| std::env::var_os(name).map(|value| (name, value))),
        )
        .env("PYTHONPATH", path)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .output()
        .expect("Python 3 is required to test the Django library");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn the_program_it_runs_is_the_machines_python() {
    use projections_extractor_django_migrations::programs;
    use serde_json::json;

    let programs = programs(&json!({"apps": ["shop"]}));
    let named: Vec<_> = programs.iter().map(|program| program.program.as_str()).collect();
    assert_eq!(named, ["python3"]);
    assert_eq!(programs[0].alternatives, ["python", "py"]);
}
