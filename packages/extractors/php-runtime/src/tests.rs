use super::*;
use projections_extractor_sdk::testing;
use std::collections::BTreeMap;
use std::fs;

#[test]
fn the_search_path_is_found_in_any_case_on_windows_alone() {
    let spelled = |name: &str| BTreeMap::from([(name.to_owned(), "/bin".to_owned())]);
    assert_eq!(search_path(&spelled("PATH"), false).as_deref(), Some("/bin"));
    assert_eq!(search_path(&spelled("Path"), true).as_deref(), Some("/bin"));
    assert_eq!(search_path(&spelled("Path"), false), None);
    assert_eq!(search_path(&BTreeMap::new(), true), None);
}

/// A built-in whose program, `cmd/echo/main.php`, reads `notes.txt` into its metadata.
const ECHO: Program = Program {
    id: "echo",
    libraries: &[],
    schema: "graph/v0",
    validate: |_| Ok(()),
};

/// The echo built-in's program.
const ECHO_PROGRAM: &str = r"<?php

declare(strict_types=1);

require __DIR__ . '/../../autoload.php';

use GitHubNext\Projections\Extractor\Extractor;
use GitHubNext\Projections\Extractor\Request;
use GitHubNext\Projections\Extractor\Schema\Extraction;

Extractor::run(fn (Request $request): Extraction => new Extraction(metadata: ['notes' => $request->readText('notes.txt')]));
";

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// A `git` in `directory` that leaves `marker` behind when it runs, and fails.
#[cfg(unix)]
fn planted_git(directory: &Path, marker: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(directory).unwrap();
    let git = directory.join("git");
    fs::write(&git, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display())).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_commit_read_from_git_objects_never_runs_a_git_the_repository_puts_on_path() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    // An installed distribution's helper directory, with the SDK and the echo built-in's program.
    let helpers = base.join("collectors");
    let extractors = helpers.join(EXTRACTORS_ASSET);
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sdk-php");
    fs::create_dir_all(&extractors).unwrap();
    fs::copy(sdk.join("autoload.php"), extractors.join("autoload.php")).unwrap();
    copy(&sdk.join("src"), &extractors.join("src"));
    fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
    fs::write(extractors.join("cmd/echo/main.php"), ECHO_PROGRAM).unwrap();
    let checkout = base.join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "committed\n").unwrap();
    // The definition grants PROJECTIONS_GIT, which names the planted Git: the bridge's own value wins.
    let definition = json!({"id": "echo", "extractor": "echo", "execution": {"environment": ["PROJECTIONS_GIT"]}});
    let request = testing::git_objects(&checkout, definition, false);
    let marker = base.join("planted-git-ran");
    // One in the checkout's `bin`, and one through a relative directory, found from where the program runs: the run's
    // own directory, beside this test's in the temporary directory.
    planted_git(&checkout.join("bin"), &marker);
    planted_git(&base.join("relative"), &marker);
    let relative = Path::new("..").join(scratch.path().file_name().unwrap()).join("relative");
    let machine = std::env::var_os("PATH").unwrap_or_default();
    for planted in [checkout.join("bin"), relative] {
        let path = std::env::join_paths(std::iter::once(planted.clone()).chain(std::env::split_paths(&machine))).unwrap();
        let found = helpers.clone();
        let cx = Context::new("echo", request.clone())
            .unwrap()
            .with_environment(BTreeMap::from([
                ("PATH".to_owned(), path.to_string_lossy().into_owned()),
                (
                    "PROJECTIONS_GIT".to_owned(),
                    checkout.join("bin").join("git").to_string_lossy().into_owned(),
                ),
            ]))
            .with_helpers(move || Ok(Some(found.clone())));
        let extraction = match run(&cx, &ECHO) {
            Ok(extraction) => extraction,
            // Without the machine's PHP 8.3 or newer, the program can't run here.
            Err(error) if format!("{error:#}").contains("needs PHP") => {
                eprintln!("skipped: {error:#}");
                return;
            }
            Err(error) => panic!("{error:#}"),
        };
        // The machine's Git reads the commit.
        assert_eq!(extraction["metadata"]["notes"], "committed\n", "{}", planted.display());
        assert!(!marker.exists(), "the git on {} ran", planted.display());
    }
}
