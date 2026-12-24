//! The `projections_django` library's own tests (`packages/extractors/sdk-python/django/tests`), its extension
//! conformance test among them, run with Python 3 and the Python SDK and the library on `PYTHONPATH`, as the built-in's
//! program runs. They need no Django.

use std::path::Path;
use std::process::Command;

#[test]
fn the_librarys_own_tests_pass() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-python/django");
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cli/python");
    let path = std::env::join_paths([sdk, library.clone()]).unwrap();
    let output = Command::new("python3")
        .args(["-m", "unittest", "discover", "-s", "tests"])
        .current_dir(&library)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("PYTHONPATH", path)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .output()
        .expect("Python 3 is required to test the Django library");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}
