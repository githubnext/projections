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
    // The runner's own executable, which runs the built-ins, runs wherever it is.
    let runner = crate::runtime::Runner::new(repository.clone(), false).with_executable(&planted);
    let argv = vec![planted.to_string_lossy().into_owned()];
    assert_eq!(
        runner.run_argv(&argv, &repository, None, 30_000, &environment).unwrap().stdout,
        "planted\n"
    );
    // `located_on` says the same for a path, and leaves a path it isn't asked to check as it is.
    let excluded: [&Path; 1] = [&repository];
    let error = located_on("bin/tool", None, Finding::Untrusted(&excluded), Some(&repository), false).unwrap_err();
    assert!(error.to_string().contains(inside), "{error}");
    assert_eq!(
        located_on("bin/tool", None, Finding::Untrusted(&excluded), None, false).unwrap(),
        "bin/tool"
    );
}
