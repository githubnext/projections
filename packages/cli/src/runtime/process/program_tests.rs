//! How the runner finds a program: on Windows, a bare name on PATH with its extension, never in the examined repository
//! or the directory the process runs in, and a batch file's arguments escaped by Rust for `cmd.exe`.

use super::{is_bare, resolve_bare, search};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// An empty file named `name` in `directory`, made with the directory.
fn file(directory: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, "").unwrap();
    file
}

fn path(directories: &[&Path]) -> std::ffi::OsString {
    std::env::join_paths(directories).unwrap()
}

#[test]
fn a_bare_name_is_one_with_neither_a_directory_nor_an_extension() {
    assert!(is_bare("elixir"));
    assert!(!is_bare("elixir.bat"));
    assert!(!is_bare("tools/extract"));
}

#[test]
fn on_windows_a_bare_name_is_found_with_its_extensions_in_the_pinned_order() {
    let scratch = tempfile::tempdir().unwrap();
    let (first, second) = (scratch.path().join("first"), scratch.path().join("second"));
    file(&first, "tool.cmd");
    file(&first, "tool.bat");
    file(&first, "tool");
    let exe = file(&second, "tool.exe");
    // In a directory, `.com`, `.exe`, `.bat` and `.cmd`, in that order, whatever `PATHEXT` says; never the bare file.
    assert_eq!(search("tool", &path(&[&first]), true, None), Some(first.join("tool.bat")));
    // The first directory that has one wins.
    assert_eq!(search("tool", &path(&[&first, &second]), true, None), Some(first.join("tool.bat")));
    assert_eq!(search("tool", &path(&[&second, &first]), true, None), Some(exe));
    // A name with an extension is found as it is.
    assert_eq!(search("tool.cmd", &path(&[&first]), true, None), Some(first.join("tool.cmd")));
}

#[test]
fn a_program_in_the_repository_or_the_working_directory_is_never_found() {
    let scratch = tempfile::tempdir().unwrap();
    let repository = scratch.path().join("repository");
    let working = scratch.path().join("working");
    let machine = scratch.path().join("machine");
    // The repository and the directory the process runs in each plant a `tool.cmd`, on PATH before the machine's.
    file(&repository.join("bin"), "tool.cmd");
    file(&working, "tool.cmd");
    let installed = file(&machine, "tool.cmd");
    let excluded: [&Path; 2] = [&repository, &working];
    let search_path = path(&[&repository.join("bin"), &working, &machine]);
    assert_eq!(search("tool", &search_path, true, Some(&excluded)), Some(installed.clone()));
    // Without the machine's, none is found, and the argv is left to Rust's own lookup, which finds only `.exe`.
    let planted_only = path(&[&repository.join("bin"), &working]);
    assert_eq!(search("tool", &planted_only, true, Some(&excluded)), None);
    // A relative directory on PATH is one the process would find from wherever it runs: passed over.
    assert_eq!(search("tool", &path(&[Path::new("bin")]), true, Some(&excluded)), None);

    let argv = vec!["tool".to_owned(), "x".to_owned()];
    let environment = |path: &std::ffi::OsString| BTreeMap::from([("Path".to_owned(), path.to_string_lossy().into_owned())]);
    let found = resolve_bare(&argv, &environment(&search_path), &excluded, true);
    assert_eq!(*found, [installed.to_string_lossy().into_owned(), "x".to_owned()]);
    assert_eq!(*resolve_bare(&argv, &environment(&planted_only), &excluded, true), *argv);
    // Elsewhere than Windows, the argv is left to the system's own lookup.
    assert_eq!(*resolve_bare(&argv, &environment(&search_path), &excluded, false), *argv);
}

#[cfg(unix)]
#[test]
fn a_link_outside_the_repository_to_a_program_in_it_is_never_found() {
    let scratch = tempfile::tempdir().unwrap();
    let repository = scratch.path().join("repository");
    let elsewhere = scratch.path().join("elsewhere");
    let planted = file(&repository, "tool.cmd");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&planted, elsewhere.join("tool.cmd")).unwrap();
    let excluded: [&Path; 1] = [&repository];
    assert_eq!(search("tool", &path(&[&elsewhere]), true, Some(&excluded)), None);
}

/// The environment a test's batch file runs with: `path`, and what `cmd.exe` needs to start.
#[cfg(windows)]
fn batch_environment(path: &std::ffi::OsStr) -> BTreeMap<String, String> {
    let mut environment = BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]);
    for name in ["SystemRoot", "ComSpec"] {
        if let Ok(value) = std::env::var(name) {
            environment.insert(name.to_owned(), value);
        }
    }
    environment
}

/// A batch file named `name` in `directory` that prints `said`.
#[cfg(windows)]
fn batch(directory: &Path, name: &str, said: &str) {
    fs::create_dir_all(directory).unwrap();
    fs::write(directory.join(name), format!("@echo off\r\necho {said}\r\n")).unwrap();
}

#[cfg(windows)]
#[test]
fn a_bare_name_runs_the_batch_file_on_path_never_one_the_repository_plants() {
    let scratch = tempfile::tempdir().unwrap();
    let repository = scratch.path().join("repository");
    let machine = scratch.path().join("machine");
    batch(&repository, "tool.cmd", "PLANTED-IN-WORKING-DIRECTORY");
    batch(&repository.join("bin"), "tool.cmd", "PLANTED-ON-PATH");
    batch(&machine, "tool.cmd", "MACHINE");
    let runner = crate::runtime::Runner::new(repository.clone(), false);
    let argv = vec!["tool".to_owned()];
    let both = path(&[&repository.join("bin"), &machine]);
    let output = runner
        .run_argv(&argv, &repository, None, 30_000, &batch_environment(&both))
        .unwrap();
    assert_eq!(output.stdout.trim(), "MACHINE");
    // With only the repository's on PATH, the bare name doesn't run at all.
    let planted = path(&[&repository.join("bin")]);
    assert!(
        runner
            .run_argv(&argv, &repository, None, 30_000, &batch_environment(&planted))
            .is_err()
    );
}

#[cfg(windows)]
#[test]
fn a_batch_files_arguments_reach_it_escaped_by_rust_never_run_or_expanded() {
    let scratch = tempfile::tempdir().unwrap();
    let repository = scratch.path().join("repository");
    let machine = scratch.path().join("machine");
    fs::create_dir_all(&repository).unwrap();
    fs::create_dir_all(&machine).unwrap();
    // `echo(%*` prints the arguments as `cmd.exe` received them, without expanding them again.
    fs::write(machine.join("show.cmd"), "@echo off\r\necho(%*\r\n").unwrap();
    let runner = crate::runtime::Runner::new(repository.clone(), false);
    let argument = r#"a"b%PATH%c&echo INJECTED^d"#;
    let argv = vec!["show".to_owned(), argument.to_owned()];
    let output = runner
        .run_argv(&argv, &repository, None, 30_000, &batch_environment(&path(&[&machine])))
        .unwrap();
    let printed = output.stdout.trim();
    // The `&` didn't start a second command, the `%PATH%` wasn't expanded, and the `^` and `"` reached the file.
    assert!(!printed.lines().any(|line| line.trim() == "INJECTED"), "{printed}");
    assert!(printed.contains("%PATH%") && printed.contains("&echo INJECTED^d"), "{printed}");
    // Rust escapes a `"` in a batch file's argument by doubling it.
    assert!(printed.contains(r#"a""b"#), "{printed}");
}
