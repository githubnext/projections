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

#[test]
fn with_two_spellings_php_is_found_on_the_last_as_the_child_sees_it() {
    let scratch = tempfile::tempdir().unwrap();
    let base = projections_extractor_sdk::canonical(scratch.path()).unwrap();
    let (first, last) = (base.join("first"), base.join("last"));
    for directory in [&first, &last] {
        fs::create_dir_all(directory).unwrap();
        let file = directory.join(format!("{PHP}{}", std::env::consts::EXE_SUFFIX));
        fs::write(&file, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    // Windows' names ignore case: of `PATH` and `Path`, the child sees the last in the map's order, `Path`.
    let environment = BTreeMap::from([
        ("PATH".to_owned(), first.to_string_lossy().into_owned()),
        ("Path".to_owned(), last.to_string_lossy().into_owned()),
    ]);
    let path = search_path(&environment, true);
    let php = projections_extractor_python_support::resolve(PHP, path.as_deref(), &[]).unwrap();
    assert_eq!(php.parent(), Some(last.as_path()));
}

/// A built-in whose program, `cmd/echo/main.php`, reads `notes.txt` into its metadata.
const ECHO: Program = Program {
    id: "echo",
    libraries: &[],
    schema: "graph/v0",
    validate: |_| Ok(()),
};

#[cfg(unix)]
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
                testing::skip_without("php", &format!("{error:#}"));
                return;
            }
            Err(error) => panic!("{error:#}"),
        };
        // The machine's Git reads the commit.
        assert_eq!(extraction["metadata"]["notes"], "committed\n", "{}", planted.display());
        assert!(!marker.exists(), "the git on {} ran", planted.display());
    }
}

/// The echo built-in's program that says what `PROJECTIONS_GIT` it got, and why the SDK refused Git, if it did.
const SIGNAL_PROGRAM: &str = r"<?php

declare(strict_types=1);

require __DIR__ . '/../../autoload.php';

use GitHubNext\Projections\Extractor\Extractor;
use GitHubNext\Projections\Extractor\Git;
use GitHubNext\Projections\Extractor\Request;
use GitHubNext\Projections\Extractor\Schema\Extraction;

Extractor::run(static function (Request $request): Extraction {
    try {
        Git::program();
        $refused = null;
    } catch (\RuntimeException $error) {
        $refused = $error->getMessage();
    }

    return new Extraction(metadata: ['signal' => getenv('PROJECTIONS_GIT'), 'refused' => $refused]);
});
";

#[test]
fn with_no_git_found_the_program_is_told_so_and_refuses_one_by_name() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let helpers = base.join("collectors");
    let extractors = helpers.join(EXTRACTORS_ASSET);
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sdk-php");
    fs::create_dir_all(&extractors).unwrap();
    fs::copy(sdk.join("autoload.php"), extractors.join("autoload.php")).unwrap();
    copy(&sdk.join("src"), &extractors.join("src"));
    fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
    fs::write(extractors.join("cmd/echo/main.php"), SIGNAL_PROGRAM).unwrap();
    let root = base.join("repository");
    fs::create_dir_all(&root).unwrap();
    let machine = std::env::var("PATH").unwrap_or_default();
    let Ok(php) = projections_extractor_python_support::resolve(PHP, Some(&machine), &[]) else {
        testing::skip_without("php", "no PHP is on PATH");
        return;
    };
    // A directory whose only program is PHP, for a PATH holding no Git.
    let directory = php.parent().unwrap().to_path_buf();
    let alone = if ["git", "git.exe"].iter().any(|git| directory.join(git).exists()) {
        #[cfg(unix)]
        {
            let alone = base.join("interpreter");
            fs::create_dir_all(&alone).unwrap();
            std::os::unix::fs::symlink(&php, alone.join(PHP)).unwrap();
            alone
        }
        #[cfg(not(unix))]
        {
            eprintln!("skipped: {} sits beside a git", php.display());
            return;
        }
    } else {
        directory
    };
    let mut environment = testing::tool_environment();
    environment.insert("PATH".to_owned(), alone.to_string_lossy().into_owned());
    let found = helpers.clone();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(environment)
        .with_files(vec![])
        .with_helpers(move || Ok(Some(found.clone())));
    let extraction = match run(&cx, &ECHO) {
        Ok(extraction) => extraction,
        Err(error) if format!("{error:#}").contains("needs PHP") => {
            testing::skip_without("php", &format!("{error:#}"));
            return;
        }
        Err(error) => panic!("{error:#}"),
    };
    // The bridge tells the program it found no Git, and the SDK never runs one by name.
    assert_eq!(extraction["metadata"]["signal"], programs::NO_GIT);
    assert_eq!(
        extraction["metadata"]["refused"],
        "git is needed on PATH, outside the repository: install Git"
    );
}

#[test]
fn php_is_found_in_paths_own_order_and_probed_with_gits_directory_first() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let helpers = base.join("collectors");
    let extractors = helpers.join(EXTRACTORS_ASSET);
    fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
    fs::write(extractors.join("autoload.php"), "").unwrap();
    fs::write(extractors.join("cmd/echo/main.php"), "").unwrap();
    let (good, legacy) = (base.join("good"), base.join("legacy"));
    // `legacy` holds the machine's Git and an older PHP, after `good`'s PHP on PATH.
    for (directory, names) in [(&good, &[PHP][..]), (&legacy, &[PHP, "git"][..])] {
        fs::create_dir_all(directory).unwrap();
        for name in names {
            let file = directory.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            fs::write(&file, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    let root = base.join("repository");
    fs::create_dir_all(&root).unwrap();
    let path = std::env::join_paths([&good, &legacy]).unwrap().into_string().unwrap();
    let runs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = runs.clone();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())))
        .with_tools(move |invocation| {
            let path = invocation.environment.get("PATH").cloned().unwrap_or_default();
            recorded.lock().unwrap().push((invocation.argv[0].clone(), path));
            let stdout = if invocation.argv.iter().any(|argument| argument.ends_with("main.php")) {
                r#"{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[]}"#.to_owned()
            } else if invocation.argv[0].contains("legacy") {
                "8.1".to_owned()
            } else {
                "8.3".to_owned()
            };
            Ok(projections_extractor_sdk::Output {
                stdout,
                stderr: String::new(),
            })
        });
    run(&cx, &ECHO).unwrap();
    let ran = runs.lock().unwrap().clone();
    // `good`'s PHP is probed and runs the program, never `legacy`'s, though Git's directory comes first on the PATH
    // both run with.
    assert!(ran.iter().all(|(program, _)| program.contains("good")), "{ran:?}");
    let confined = std::env::join_paths([&legacy, &good]).unwrap().into_string().unwrap();
    assert!(ran.iter().all(|(_, path)| *path == confined), "{ran:?}");
}

#[test]
fn php_and_its_probe_run_in_the_runs_own_directory_never_the_repositorys() {
    let scratch = tempfile::tempdir().unwrap();
    let base = projections_extractor_sdk::canonical(scratch.path()).unwrap();
    let helpers = base.join("collectors");
    let extractors = helpers.join(EXTRACTORS_ASSET);
    fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
    fs::write(extractors.join("autoload.php"), "").unwrap();
    fs::write(extractors.join("cmd/echo/main.php"), "").unwrap();
    let machine = base.join("machine");
    fs::create_dir_all(&machine).unwrap();
    let php = machine.join(format!("{PHP}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&php, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&php, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let root = base.join("repository");
    fs::create_dir_all(&root).unwrap();
    let directories = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = directories.clone();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), machine.to_string_lossy().into_owned())]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())))
        .with_tools(move |invocation| {
            recorded.lock().unwrap().push(invocation.cwd.to_path_buf());
            let stdout = if invocation.argv.iter().any(|argument| argument.ends_with("main.php")) {
                r#"{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[]}"#.to_owned()
            } else {
                "8.3".to_owned()
            };
            Ok(projections_extractor_sdk::Output {
                stdout,
                stderr: String::new(),
            })
        });
    run(&cx, &ECHO).unwrap();
    let directories = directories.lock().unwrap();
    // The probe and the program, each in the run's own directory, which is gone once the run ends.
    assert_eq!(directories.len(), 2, "{directories:?}");
    for directory in directories.iter() {
        assert!(!directory.starts_with(&root), "{}", directory.display());
        let name = directory.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with(".projections-php-"), "{}", directory.display());
    }
}
