//! The search path a bridge's program runs other programs by name from.

use super::{ChildPath, GIT, GIT_VARIABLE, NO_CURRENT_DIRECTORY, NO_GIT, child_path};
#[cfg(unix)]
use super::{GIT_NEEDED, confine};
#[cfg(unix)]
use crate::programs::repository_directories_from;
#[cfg(unix)]
use crate::{Failed, Summaries, testing};
#[cfg(unix)]
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A file named `name` in `directory`, made with the directory, that may run.
fn program(directory: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    file
}

/// An environment whose search path, spelled `name`, is `directories`.
fn spelled(name: &str, directories: &[PathBuf]) -> BTreeMap<String, String> {
    let path = std::env::join_paths(directories).unwrap().into_string().unwrap();
    BTreeMap::from([(name.to_owned(), path), ("TZ".to_owned(), "UTC".to_owned())])
}

fn joined(directories: &[&Path]) -> String {
    std::env::join_paths(directories).unwrap().into_string().unwrap()
}

#[cfg(unix)]
#[test]
fn the_programs_directories_come_first_and_only_absolute_directories_outside_the_repository_are_kept() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let repository = base.join("repository");
    let (machine, node, other) = (base.join("machine"), base.join("node"), base.join("other"));
    // The repository's `git` comes first on PATH, absolute and through a relative directory, and a directory with
    // neither program is on it too.
    program(&repository.join("bin"), GIT);
    program(&machine, GIT);
    program(&node, "node");
    program(&other, "make");
    let relative = PathBuf::from("repository/bin");
    let environment = spelled(
        "PATH",
        &[repository.join("bin"), relative, other.clone(), node.clone(), machine.clone()],
    );
    let confined = child_path(&environment, &[GIT, "node", "absent"], &[&repository], false).unwrap();
    assert_eq!(confined.name, "PATH");
    // The programs' directories first, in the search path's order, not the programs', then the others kept, for what a
    // version manager's shim runs by name.
    assert_eq!(confined.value, joined(&[&node, &machine, &other]));
    assert_eq!(confined.found(GIT), Some(machine.join(GIT).as_path()));
    assert_eq!(confined.found("absent"), None);

    // With the repository's `git` alone, git isn't found and its directory isn't kept.
    let environment = spelled("PATH", &[repository.join("bin"), PathBuf::from("repository/bin")]);
    let confined = child_path(&environment, &[GIT], &[&repository], false).unwrap();
    // No directory left: a search path that searches nothing, never an empty one, which Unix reads as the working
    // directory.
    assert_eq!(
        (confined.value.as_str(), confined.found(GIT)),
        (crate::programs::NO_SEARCH_PATH, None)
    );
}

#[cfg(unix)]
#[test]
fn with_nothing_kept_a_child_never_finds_a_program_where_it_runs() {
    let scratch = tempfile::tempdir().unwrap();
    let repository = crate::canonical(scratch.path()).unwrap().join("repository");
    std::fs::create_dir_all(&repository).unwrap();
    let planted = repository.join("planted");
    std::fs::write(&planted, "#!/bin/sh\necho ran\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&planted, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let environment = spelled("PATH", std::slice::from_ref(&repository));
    let confined = child_path(&environment, &[GIT], &[&repository], false).unwrap();
    // A shell given only that PATH, run where the planted program is, finds nothing by its name.
    let output = std::process::Command::new("/bin/sh")
        .args(["-c", "command -v planted || echo none"])
        .current_dir(&repository)
        .env_clear()
        .env(&confined.name, &confined.value)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "none");
}

#[cfg(unix)]
#[test]
fn a_link_into_the_repository_beside_another_program_fails_rather_than_running() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let repository = base.join("repository");
    let (shared, machine) = (base.join("shared"), base.join("machine"));
    // `shared` holds the machine's `node` and a link to the repository's `git`, which a lookup would find first.
    program(&shared, "node");
    program(&repository.join("bin"), GIT);
    std::os::unix::fs::symlink(repository.join("bin").join(GIT), shared.join(GIT)).unwrap();
    program(&machine, GIT);
    let environment = spelled("PATH", &[shared.clone(), machine]);
    let error = child_path(&environment, &[GIT, "node"], &[&repository], false).unwrap_err();
    assert!(format!("{error:#}").contains("would run in place of"), "{error:#}");
    // With no other `git` on PATH, the link would run as git.
    let environment = spelled("PATH", &[shared]);
    let error = child_path(&environment, &[GIT, "node"], &[&repository], false).unwrap_err();
    assert!(format!("{error:#}").contains("would run as git"), "{error:#}");
}

#[test]
fn on_windows_a_program_is_found_only_as_an_exe_and_nothing_else_of_its_name_runs_first() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let repository = base.join("repository");
    let (scripts, machine) = (base.join("scripts"), base.join("machine"));
    program(&repository.join("bin"), "git.exe");
    // A batch file of the name is never found as Git, so its directory doesn't come first.
    program(&scripts, "git.cmd");
    let git = program(&machine, "git.exe");
    let environment = spelled("Path", &[repository.join("bin"), scripts.clone(), machine.clone()]);
    let confined = child_path(&environment, &[GIT], &[&repository], true).unwrap();
    assert_eq!(confined.value, joined(&[&machine, &scripts]));
    assert_eq!(confined.found(GIT), Some(git.as_path()));
    // Node tries `.com` before `.exe` in a directory: one beside the Git found would run in its place.
    program(&machine, "git.com");
    let error = child_path(&environment, &[GIT], &[&repository], true).unwrap_err();
    assert!(format!("{error:#}").contains("would run in place of"), "{error:#}");
}

#[test]
fn on_windows_the_search_path_spelled_path_still_gets_the_vetted_value_under_its_own_spelling() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let repository = base.join("repository");
    let machine = base.join("machine");
    program(&repository.join("bin"), "git.exe");
    program(&machine, "git.exe");
    let mut environment = spelled("Path", &[repository.join("bin"), machine.clone()]);
    let confined = child_path(&environment, &[GIT], &[&repository], true).unwrap();
    assert_eq!(
        (confined.name.as_str(), confined.value.as_str()),
        ("Path", joined(&[&machine]).as_str())
    );
    confined.apply(&mut environment);
    assert_eq!(
        environment,
        BTreeMap::from([
            ("Path".to_owned(), joined(&[&machine])),
            (GIT_VARIABLE.to_owned(), machine.join("git.exe").to_string_lossy().into_owned()),
            (NO_CURRENT_DIRECTORY.to_owned(), "1".to_owned()),
            ("TZ".to_owned(), "UTC".to_owned())
        ])
    );

    // Of two spellings, the child sees the last in the map's order, `Path` after `PATH`; only the vetted one is left.
    let mut both = spelled("PATH", &[repository.join("bin")]);
    both.insert("Path".to_owned(), joined(&[&repository.join("bin"), &machine]));
    let confined = child_path(&both, &[GIT], &[&repository], true).unwrap();
    confined.apply(&mut both);
    assert_eq!(both.get("Path"), Some(&joined(&[&machine])));
    assert!(!both.contains_key("PATH"), "{both:?}");
}

#[test]
fn elsewhere_only_path_is_the_search_path_and_other_spellings_are_removed() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let machine = base.join("machine");
    program(&machine, GIT);
    let mut environment = spelled("Path", std::slice::from_ref(&machine));
    let confined = child_path(&environment, &[GIT], &[], false).unwrap();
    assert_eq!(
        confined,
        ChildPath {
            name: "PATH".to_owned(),
            value: crate::programs::NO_SEARCH_PATH.to_owned(),
            found: Vec::new(),
            git: true,
        }
    );
    confined.apply(&mut environment);
    assert_eq!(environment.get("PATH").map(String::as_str), Some(crate::programs::NO_SEARCH_PATH));
    assert!(!environment.contains_key("Path"), "{environment:?}");
    // Git was searched for and not found: the variable says so.
    assert_eq!(environment.get(GIT_VARIABLE).map(String::as_str), Some(NO_GIT));
}

#[cfg(unix)]
#[test]
fn reading_git_objects_fails_plainly_without_a_git_outside_the_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let checkout = scratch.path().canonicalize().unwrap().join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "notes\n").unwrap();
    let request = testing::git_objects(&checkout, json!({"id": "echo", "extractor": "echo"}), false);
    program(&checkout.join("bin"), GIT);
    let cx = crate::Context::new("echo", request).unwrap();
    let mut environment = spelled("PATH", &[checkout.join("bin")]);
    let error = confine(&cx, &mut environment, &[GIT]).unwrap_err();
    assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, GIT_NEEDED);

    // Read from a directory on disk, a program that doesn't read Git objects starts without one.
    let root = scratch.path().canonicalize().unwrap().join("root");
    fs::create_dir_all(&root).unwrap();
    let cx = testing::context(&root, json!({"id": "echo", "extractor": "echo"}));
    let mut environment = spelled("PATH", std::slice::from_ref(&root));
    assert_eq!(confine(&cx, &mut environment, &[GIT]).unwrap().found(GIT), None);
    assert_eq!(environment.get("PATH").map(String::as_str), Some(crate::programs::NO_SEARCH_PATH));
}

#[test]
fn the_git_found_is_given_by_its_path_over_any_the_definition_grants() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let repository = base.join("repository");
    let machine = base.join("machine");
    let name = if cfg!(windows) { "git.exe" } else { GIT };
    let planted = program(&repository, name);
    let git = program(&machine, name);
    // A definition granting the variable, in another spelling too, names the repository's Git: the one found wins.
    let mut environment = spelled("PATH", std::slice::from_ref(&machine));
    environment.insert(GIT_VARIABLE.to_owned(), planted.to_string_lossy().into_owned());
    environment.insert("projections_git".to_owned(), planted.to_string_lossy().into_owned());
    let confined = child_path(&environment, &[GIT], &[&repository], cfg!(windows)).unwrap();
    confined.apply(&mut environment);
    assert_eq!(environment.get(GIT_VARIABLE), Some(&git.to_string_lossy().into_owned()));
    assert!(!environment.contains_key("projections_git"), "{environment:?}");
    // With no Git found, the granted one is replaced by the value that says there is none, never passed on.
    let mut environment = spelled("PATH", std::slice::from_ref(&repository));
    environment.insert(GIT_VARIABLE.to_owned(), planted.to_string_lossy().into_owned());
    let confined = child_path(&environment, &[GIT], &[&repository], cfg!(windows)).unwrap();
    confined.apply(&mut environment);
    assert_eq!(environment.get(GIT_VARIABLE).map(String::as_str), Some(NO_GIT));
    assert_eq!(environment.get(NO_CURRENT_DIRECTORY), Some(&"1".to_owned()));
    // A program that runs no Git by name gets no variable, and a granted one is removed.
    let mut environment = spelled("PATH", std::slice::from_ref(&machine));
    environment.insert(GIT_VARIABLE.to_owned(), planted.to_string_lossy().into_owned());
    let confined = child_path(&environment, &["node"], &[&repository], cfg!(windows)).unwrap();
    confined.apply(&mut environment);
    assert!(!environment.contains_key(GIT_VARIABLE), "{environment:?}");
}

#[cfg(unix)]
#[test]
fn a_checkout_whose_git_directory_is_elsewhere_is_excluded_wherever_the_run_is() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (checkout, metadata, machine) = (base.join("checkout"), base.join("metadata"), base.join("machine"));
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "notes\n").unwrap();
    // `git init --separate-git-dir`, with no `core.worktree` naming the checkout: the request names only `metadata`.
    let output = std::process::Command::new("git")
        .args(["init", "-q", "--separate-git-dir"])
        .arg(&metadata)
        .current_dir(&checkout)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let tree = {
        let git = |args: &[&str]| {
            let output = std::process::Command::new("git")
                .args(args)
                .current_dir(&checkout)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        git(&["add", "-A"]);
        git(&["write-tree"])
    };
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "echo", "definition": {"id": "echo", "extractor": "echo"}},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": metadata, "tree": tree},
            "revision": {"kind": "commit", "ref": "HEAD", "commit": tree, "dirty": false}
        },
        "capabilities": {"trusted": false, "network": false}
    });
    let cx = crate::Context::new("echo", request).unwrap();
    program(&checkout.join("bin"), GIT);
    let git = program(&machine, GIT);
    let environment = spelled("PATH", &[checkout.join("bin"), machine.clone()]);
    // Run from inside the checkout, it is excluded, though the request doesn't name it.
    let directories = repository_directories_from(&cx, Some(&checkout.join("bin")));
    let excluded: Vec<&Path> = directories.iter().map(PathBuf::as_path).collect();
    let confined = child_path(&environment, &[GIT], &excluded, false).unwrap();
    assert_eq!(confined.found(GIT), Some(git.as_path()));
    assert_eq!(confined.value, joined(&[&machine]));
    // Run from elsewhere, nothing under the Git directory names it, but its own `.git` file leads there.
    let directories = repository_directories_from(&cx, Some(&machine));
    assert!(
        !directories.iter().any(|directory| directory.starts_with(&checkout)),
        "{directories:?}"
    );
    let excluded: Vec<&Path> = directories.iter().map(PathBuf::as_path).collect();
    let confined = child_path(&environment, &[GIT], &excluded, false).unwrap();
    assert_eq!(confined.found(GIT), Some(git.as_path()));
    assert_eq!(confined.value, joined(&[&machine]));
}
