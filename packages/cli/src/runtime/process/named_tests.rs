//! How the runner starts a program named by a path without trust: only outside the examined repository and the
//! directory it runs in, but for its own executable.

use super::{Finding, located_on};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A shell script `name` in `directory` that prints `said`, made with the directory.
fn script(directory: &Path, name: &str, said: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, format!("#!/bin/sh\necho {said}\n")).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    file
}

/// What `argv` writes run by `runner` in `cwd` as the runner launches a built-in extractor (`Bounds::builtin`).
fn launched_builtin(
    runner: &crate::runtime::Runner,
    argv: &[String],
    cwd: &Path,
    environment: &BTreeMap<String, String>,
) -> anyhow::Result<String> {
    let bounds = crate::runtime::process::Bounds {
        builtin: true,
        purpose: "test",
        ..crate::runtime::process::Bounds::stdout(1024 * 1024)
    };
    let (stdout, _, _) = runner.run_within(argv, cwd, None, 30_000, environment, &bounds)?;
    Ok(String::from_utf8(stdout)?)
}

#[test]
fn without_trust_a_program_named_by_a_path_runs_only_outside_the_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (repository, machine, elsewhere) = (base.join("repository"), base.join("machine"), base.join("elsewhere"));
    fs::create_dir_all(&elsewhere).unwrap();
    let planted = script(&repository.join("bin"), "tool", "planted");
    let installed = script(&machine, "tool", "installed");
    std::os::unix::fs::symlink(&planted, machine.join("linked")).unwrap();
    let environment = BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]);
    let run = |trust: bool, program: &Path, cwd: &Path| {
        let runner = crate::runtime::Runner::new(repository.clone(), trust);
        let argv = vec![program.to_string_lossy().into_owned()];
        runner.run_argv(&argv, cwd, None, 30_000, &environment).map(|output| output.stdout)
    };
    let inside = "is inside the examined repository or the directory it runs in, where a program never runs from without --trust";
    // However the repository's program is named: relative, absolute, through `..` from outside or through a link.
    for (program, cwd) in [
        (Path::new("bin/tool"), &repository),
        (planted.as_path(), &elsewhere),
        (Path::new("../repository/bin/tool"), &elsewhere),
        (&machine.join("linked"), &elsewhere),
    ] {
        let error = format!("{:#}", run(false, program, cwd).unwrap_err());
        assert!(error.contains(inside), "{}: {error}", program.display());
        assert_eq!(run(true, program, cwd).unwrap(), "planted\n", "{}", program.display());
    }
    // Outside it, it runs without trust, named absolutely or from where it runs.
    assert_eq!(run(false, &installed, &repository).unwrap(), "installed\n");
    assert_eq!(run(false, Path::new("../machine/tool"), &elsewhere).unwrap(), "installed\n");
    // The runner's own executable runs wherever it is when it launches a built-in, and only then: named by a command
    // that isn't a built-in's launch, it is a path like any other.
    let runner = crate::runtime::Runner::new(repository.clone(), false).with_executable(&planted);
    let argv = vec![planted.to_string_lossy().into_owned()];
    assert_eq!(launched_builtin(&runner, &argv, &repository, &environment).unwrap(), "planted\n");
    let error = format!("{:#}", runner.run_argv(&argv, &repository, None, 30_000, &environment).unwrap_err());
    assert!(error.contains(inside), "{error}");
    // `located_on` says the same for a path, and leaves a path it isn't asked to check as it is.
    let excluded: [&Path; 1] = [&repository];
    let error = located_on("bin/tool", None, Finding::Untrusted(&excluded), Some(&repository), false).unwrap_err();
    assert!(error.to_string().contains(inside), "{error}");
    assert_eq!(
        located_on("bin/tool", None, Finding::Untrusted(&excluded), None, false).unwrap(),
        "bin/tool"
    );
}

/// A checkout at `directory`: a `.git` Git takes for a checkout's.
fn checkout_in(directory: &Path) {
    let dot_git = directory.join(".git");
    fs::create_dir_all(dot_git.join("objects")).unwrap();
    fs::create_dir_all(dot_git.join("refs")).unwrap();
    fs::write(dot_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

#[test]
fn without_trust_a_program_in_the_checkout_a_command_or_the_runner_runs_in_is_refused() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (repository, outer) = (base.join("repository"), base.join("outer"));
    fs::create_dir_all(&repository).unwrap();
    checkout_in(&outer);
    let cwd = outer.join("sub");
    fs::create_dir_all(&cwd).unwrap();
    let planted = script(&outer.join("bin"), "tool", "planted");
    let environment = BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]);
    let inside = "is inside the examined repository or the directory it runs in, where a program never runs from without --trust";
    let run = |trust: bool, argv: &[String], cwd: &Path| {
        // Another executable runs the built-ins, so none of these is the runner's own.
        let runner = crate::runtime::Runner::new(repository.clone(), trust).with_executable(base.join("projections"));
        runner.run_argv(argv, cwd, None, 30_000, &environment).map(|output| output.stdout)
    };
    // In the checkout the command runs in, though outside the repository and its own directory.
    let argv = [planted.to_string_lossy().into_owned()];
    let error = format!("{:#}", run(false, &argv, &cwd).unwrap_err());
    assert!(error.contains(inside), "{error}");
    assert_eq!(run(true, &argv, &cwd).unwrap(), "planted\n");
    // In the checkout this process runs in: this test's own executable, when its build is in this repository's checkout.
    let here = std::env::current_dir().unwrap();
    let own = std::env::current_exe().unwrap().canonicalize().unwrap();
    let checkout = projections_extractor_sdk::programs::enclosing_checkout(&here);
    if here.ancestors().any(|directory| directory.join(".git").exists()) && own.starts_with(&checkout) {
        let argv = [own.to_string_lossy().into_owned(), "--list".to_owned()];
        let error = format!("{:#}", run(false, &argv, &repository).unwrap_err());
        assert!(error.contains(inside), "{error}");
    }
}

#[test]
fn only_the_runners_own_executable_is_exempt_not_a_file_whose_name_reads_the_same_as_unicode() {
    use std::os::unix::ffi::OsStrExt;
    let scratch = tempfile::tempdir().unwrap();
    let repository = scratch.path().canonicalize().unwrap().join("repository");
    let planted = script(&repository.join("bin"), "tool-\u{FFFD}", "planted");
    // The runner's executable, `tool-\xFF`, isn't UTF-8; made Unicode, its name reads as the planted file's.
    let own = repository.join("bin").join(std::ffi::OsStr::from_bytes(b"tool-\xFF"));
    assert_eq!(own.to_string_lossy(), planted.to_string_lossy());
    let runner = crate::runtime::Runner::new(repository.clone(), false).with_executable(&own);
    let argv = [planted.to_string_lossy().into_owned()];
    let environment = BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]);
    let error = format!("{:#}", launched_builtin(&runner, &argv, &repository, &environment).unwrap_err());
    assert!(error.contains("is inside the examined repository"), "{error}");
}

#[test]
fn without_trust_a_path_s_links_are_followed_before_its_dot_dot_and_what_the_system_opens_is_checked() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (repository, tools) = (base.join("repository"), base.join("tools"));
    fs::create_dir_all(tools.join("versions").join("bin")).unwrap();
    fs::create_dir_all(repository.join("bin").join("sub")).unwrap();
    script(&tools.join("versions"), "python", "kernels");
    std::os::unix::fs::symlink(tools.join("versions").join("bin"), tools.join("link")).unwrap();
    script(&repository.join("bin"), "python", "planted");
    std::os::unix::fs::symlink(repository.join("bin").join("sub"), tools.join("into")).unwrap();
    script(&tools, "python", "lexical");
    let elsewhere = base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let environment = BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]);
    let runner = crate::runtime::Runner::new(repository.clone(), false);
    let run = |named: &Path| {
        let argv = [named.to_string_lossy().into_owned()];
        runner
            .run_argv(&argv, &elsewhere, None, 30_000, &environment)
            .map(|output| output.stdout)
    };
    // The file the system opens for `link/../python` runs, not the `python` beside `link`.
    assert_eq!(run(&tools.join("link").join("..").join("python")).unwrap(), "kernels\n");
    // One the system opens in the repository is refused, though its text names a file outside it.
    let error = format!("{:#}", run(&tools.join("into").join("..").join("python")).unwrap_err());
    assert!(error.contains("is inside the examined repository"), "{error}");
}
