//! The programs a command that reaches the network starts: the runner's own, on Windows only as its `.exe`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn path(directories: &[&Path]) -> std::ffi::OsString {
    std::env::join_paths(directories).unwrap()
}

/// Runs the GitHub CLI's `api` through the network gate as a runner in `repository` would, on `PATH` `path`.
fn permitted_gh(repository: &Path, path: &std::ffi::OsStr) -> anyhow::Result<String> {
    let runner = crate::runtime::Runner::new(repository.to_path_buf());
    let permit = crate::network::allow(&runner, crate::network::Basis::Command("test"), "testing the GitHub CLI's lookup")?;
    let mut environment = BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]);
    if let Ok(root) = std::env::var("SystemRoot") {
        environment.insert("SystemRoot".to_owned(), root);
    }
    crate::network::gh(&runner, &permit, crate::network::GH, &["api"], repository, &environment, 30_000)
}

#[cfg(windows)]
#[test]
fn the_github_cli_is_absent_with_only_a_batch_file_of_its_name() {
    let scratch = tempfile::tempdir().unwrap();
    let (repository, machine) = (scratch.path().join("repository"), scratch.path().join("machine"));
    let ran = scratch.path().join("ran.txt");
    fs::create_dir_all(&repository).unwrap();
    fs::create_dir_all(&machine).unwrap();
    fs::write(
        machine.join(format!("{}.cmd", crate::network::GH)),
        format!("@echo off\r\necho ran> \"{}\"\r\n", ran.display()),
    )
    .unwrap();
    let error = permitted_gh(&repository, &path(&[&machine])).unwrap_err();
    assert!(error.chain().any(|cause| cause.is::<crate::runtime::StartFailure>()), "{error:#}");
    assert!(!ran.exists(), "the GitHub CLI's batch file ran");
}
