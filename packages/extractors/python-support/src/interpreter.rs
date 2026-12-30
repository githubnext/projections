//! Which Python runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `python3` it puts on `PATH`, or a virtual environment it holds. Each launcher is resolved to the file it runs,
//! through `PATH` and symlinks, before it runs, and one inside the repository is passed over ([`resolve`]).

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The launchers tried in order, as Python 3 is called on each platform: `python3` on macOS and Linux, `python` or the
/// `py -3` launcher on Windows.
pub const DEFAULT_LAUNCHERS: [&[&str]; 3] = [&["python3"], &["python"], &["py", "-3"]];

/// The first file named `program` on `path` outside `repositories` (canonical directories), found as the runner finds a
/// program it starts without trust ([`programs::search`]): never in a relative directory of `path`, which names a
/// different directory from each place a program runs, nor in, or linking into, one of `repositories` or another place
/// their repository holds code (its other worktrees, its main checkout, its common Git directory).
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let path = OsStr::new(path.unwrap_or_default());
    // On Windows an interpreter is an `.exe`, never a batch file of its name earlier on `PATH` (a version manager's
    // shim), which the bridge doesn't start and `projections doctor` never asks its version.
    let name = if cfg!(windows) && programs::is_bare(program) {
        format!("{program}.exe")
    } else {
        program.to_owned()
    };
    if let Some(file) = programs::search(&name, path, cfg!(windows), Some(&excluded)) {
        return Ok(file);
    }
    // Why not: one of its name in an absolute directory of `path` is inside, else there is none.
    let absolute = std::env::join_paths(std::env::split_paths(path).filter(|directory| directory.is_absolute()))?;
    match programs::search(&name, &absolute, cfg!(windows), None) {
        Some(file) => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs",
            file.display()
        ),
        None => bail!("{program} isn't on PATH"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A script at `file` that may run.
    fn script(file: &Path) {
        fs::write(file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn an_interpreter_inside_the_repository_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let repository = scratch.path().join("repository");
        let tools = scratch.path().join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        // As the platform names a program: `python3.exe` on Windows, which the search tries for `python3`.
        let file = format!("python3{}", std::env::consts::EXE_SUFFIX);
        script(&repository.join("bin").join(&file));
        script(&tools.join(&file));
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("python3", path.to_str(), &repositories).unwrap(), tools.join(&file));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("python3", only.to_str(), &repositories).is_err());
        assert!(resolve("python9", path.to_str(), &repositories).is_err());
        // A link outside the repository to an interpreter inside it is passed over too.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(repository.join("bin/python3"), tools.join("python")).unwrap();
            let outside = std::env::join_paths([tools.clone()]).unwrap();
            assert!(resolve("python", outside.to_str(), &repositories).is_err());
            // So is a virtual environment's interpreter, a link out to the machine's, in a checkout reached through a
            // link to it.
            fs::create_dir_all(repository.join(".venv/bin")).unwrap();
            std::os::unix::fs::symlink(tools.join("python3"), repository.join(".venv/bin/python3")).unwrap();
            std::os::unix::fs::symlink(&repository, scratch.path().join("alias")).unwrap();
            let aliased = std::env::join_paths([scratch.path().join("alias/.venv/bin")]).unwrap();
            assert!(resolve("python3", aliased.to_str(), &repositories).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_relative_path_entry_is_passed_over_even_when_it_names_a_directory_outside_the_repository() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let repository = base.join("repository");
        fs::create_dir_all(&repository).unwrap();
        fs::create_dir_all(base.join("tools")).unwrap();
        script(&base.join("tools/python3"));
        // `tools`, outside the repository, named relative to this process's directory.
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.components().skip(1) {
            relative.push("..");
        }
        let relative = relative.join(base.join("tools").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("python3").is_file());
        let repositories = [repository.clone()];
        let error = resolve("python3", relative.to_str(), &repositories).unwrap_err();
        assert_eq!(format!("{error:#}"), "python3 isn't on PATH");
        // As an absolute directory, it is found.
        let absolute = base.join("tools");
        assert_eq!(
            resolve("python3", absolute.to_str(), &repositories).unwrap(),
            absolute.join("python3")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_run_earlier_on_path_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let (first, second) = (scratch.path().join("first"), scratch.path().join("second"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("python3"), "not a program\n").unwrap();
        script(&second.join("python3"));
        let path = std::env::join_paths([&first, &second]).unwrap();
        assert_eq!(resolve("python3", path.to_str(), &[]).unwrap(), second.join("python3"));
    }
    /// Runs `git` in `directory` with no system or global configuration.
    #[cfg(unix)]
    fn git(directory: &Path, arguments: &[&str]) {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(arguments)
            .current_dir(directory)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }

    // A linked worktree of the repository, or its main checkout, is the repository's as much as the checkout examined:
    // a python3 in either is passed over, though neither is under the directories given.
    #[cfg(unix)]
    #[test]
    fn a_python_in_another_worktree_of_the_repository_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (main, linked, tools) = (base.join("main"), base.join("linked"), base.join("tools"));
        fs::create_dir_all(&main).unwrap();
        fs::write(main.join("notes.txt"), "notes\n").unwrap();
        git(&main, &["init", "-q"]);
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-qm", "one"]);
        git(&main, &["worktree", "add", "-q", &linked.to_string_lossy()]);
        for directory in [main.join("bin"), linked.join("bin"), tools.clone()] {
            fs::create_dir_all(&directory).unwrap();
            script(&directory.join("python3"));
        }
        let path = std::env::join_paths([linked.join("bin"), main.join("bin"), tools.clone()]).unwrap();
        // The linked worktree examined: the main checkout's `bin` is passed over too.
        let examined = [linked.canonicalize().unwrap()];
        assert_eq!(resolve("python3", path.to_str(), &examined).unwrap(), tools.join("python3"));
        // The main checkout examined: the linked worktree's `bin` is passed over too.
        let examined = [main.canonicalize().unwrap()];
        assert_eq!(resolve("python3", path.to_str(), &examined).unwrap(), tools.join("python3"));
    }

    // On Windows a batch file of the interpreter's name earlier on PATH is passed over for the `.exe`.
    #[cfg(windows)]
    #[test]
    fn a_batch_file_of_the_interpreters_name_is_passed_over_for_its_exe() {
        let scratch = tempfile::tempdir().unwrap();
        let (shims, tools) = (scratch.path().join("shims"), scratch.path().join("tools"));
        fs::create_dir_all(&shims).unwrap();
        fs::create_dir_all(&tools).unwrap();
        fs::write(shims.join("python3.cmd"), "@exit /b 1\r\n").unwrap();
        fs::write(tools.join("python3.exe"), "").unwrap();
        let path = std::env::join_paths([shims, tools.clone()]).unwrap();
        assert_eq!(resolve("python3", path.to_str(), &[]).unwrap(), tools.join("python3.exe"));
    }
}
