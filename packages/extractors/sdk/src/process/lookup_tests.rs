//! How the SDK's runner finds a tool named without a directory.

use super::Lookup;
use crate::programs::path_of;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A program `name` in `directory`, made with the directory, that runs on Unix.
fn program(directory: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    file
}

fn path(directories: &[&Path]) -> BTreeMap<String, String> {
    let joined = std::env::join_paths(directories).unwrap();
    BTreeMap::from([("PATH".to_owned(), joined.to_string_lossy().into_owned())])
}

#[test]
fn the_path_a_child_sees_is_the_last_spelling_on_windows_and_only_path_elsewhere() {
    let both = BTreeMap::from([("PATH".to_owned(), "a".to_owned()), ("Path".to_owned(), "b".to_owned())]);
    assert_eq!(path_of(&both, true).unwrap(), "b");
    assert_eq!(path_of(&both, false).unwrap(), "a");
    let only = BTreeMap::from([("Path".to_owned(), "b".to_owned())]);
    assert_eq!(path_of(&only, false), None);
    assert_eq!(path_of(&only, true).unwrap(), "b");
}

#[test]
fn a_program_with_a_directory_runs_as_written() {
    let found = Lookup.find_on("./gradlew", &BTreeMap::new(), false).unwrap();
    assert_eq!(found.program, Path::new("./gradlew"));
    assert!(found.environment.is_empty());
}

#[cfg(unix)]
#[test]
fn a_tool_is_found_on_path_as_a_shell_finds_it_but_never_through_a_relative_entry() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let checkout = base.join("checkout");
    let own = program(&checkout.join("bin"), "node");
    let found = Lookup.find_on("node", &path(&[&checkout.join("bin")]), false).unwrap();
    assert_eq!(found.program, own);
    assert!(found.environment.is_empty());
    let relative = BTreeMap::from([("PATH".to_owned(), "bin".to_owned())]);
    let error = Lookup.find_on("node", &relative, false).err().unwrap();
    assert!(error.to_string().contains("relative directories"), "{error}");
}

#[test]
fn on_windows_a_batch_file_runs_as_the_runner_starts_one() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let npm = program(&base.join("node"), "npm.cmd");
    // Spelled as Windows spells it, with a relative entry first.
    let joined = std::env::join_paths([Path::new("relative"), &base.join("node")]).unwrap();
    let environment = BTreeMap::from([("Path".to_owned(), joined.to_string_lossy().into_owned())]);
    let found = Lookup.find_on("npm", &environment, true).unwrap();
    assert_eq!(found.program, npm);
    let kept = base.join("node").to_string_lossy().into_owned();
    assert_eq!(
        found.environment,
        [
            ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), kept),
        ]
    );
}

#[test]
fn on_windows_the_batch_files_path_replaces_every_spelling_the_tool_had() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    program(&base.join("node"), "npm.cmd");
    let joined = std::env::join_paths([Path::new("relative"), &base.join("node")]).unwrap();
    let environment = BTreeMap::from([("Path".to_owned(), joined.to_string_lossy().into_owned())]);
    let found = Lookup.find_on("npm", &environment, true).unwrap();
    let merged = crate::process::with_overrides(&environment, found.environment.clone(), true);
    // One spelling, which the child sees: the absolute directory alone.
    let kept = base.join("node").to_string_lossy().into_owned();
    assert_eq!(
        merged,
        BTreeMap::from([
            ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), kept.clone()),
        ])
    );
    assert_eq!(path_of(&merged, true).unwrap(), kept.as_str());
    // Elsewhere `Path` is another variable, which stays.
    let merged = crate::process::with_overrides(&environment, found.environment, false);
    assert_eq!(merged["Path"], joined.to_string_lossy());
}

#[cfg(unix)]
#[test]
fn a_tool_without_a_path_is_found_on_the_runners_and_an_empty_path_searches_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (checkout, machine) = (base.join("checkout"), base.join("machine"));
    let installed = program(&machine, "sh");
    let fallback = std::env::join_paths([machine.clone()]).unwrap();
    let none = BTreeMap::new();
    // No `PATH` at all: the runner's, by the same rules.
    let found = Lookup.find_with("sh", &none, Some(&fallback), false).unwrap();
    assert_eq!(found.program, installed);
    // An empty `PATH` is no reason to look elsewhere, nor is an empty entry the directory it runs in.
    let empty = BTreeMap::from([("PATH".to_owned(), String::new())]);
    program(&checkout, "sh");
    let error = Lookup.find_with("sh", &empty, Some(&fallback), false).err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    let separators = BTreeMap::from([("PATH".to_owned(), "::".to_owned())]);
    assert!(Lookup.find_with("sh", &separators, Some(&fallback), false).is_err());
}

#[test]
fn on_windows_a_name_with_a_drive_or_a_stream_runs_as_written() {
    for named in ["node.exe::$DATA", "C:node"] {
        assert_eq!(Lookup.find_on(named, &BTreeMap::new(), true).unwrap().program, Path::new(named));
    }
    // Elsewhere, it is a name searched for.
    assert!(Lookup.find_on("C:node", &BTreeMap::new(), false).is_err());
}
