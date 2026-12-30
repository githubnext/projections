//! Which Ruby runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `ruby` it puts on `PATH`, or a Ruby its version manager's files in the repository point at. The launcher is
//! resolved to the file it runs, through `PATH` and symlinks, before it runs, and one inside the repository is passed
//! over ([`resolve`]). The same rule as python-support's, kept beside it so each interim bridge is deleted on its own.

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The launcher, as Ruby is called on every platform: `ruby` (`ruby.exe` on Windows).
pub const LAUNCHER: &str = "ruby";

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

/// The directories holding the examined repository, which no Ruby inside runs from ([`resolve`]): the SDK's, so every
/// bridge keeps out of the same ones, the checkout this process runs in among them.
pub use projections_extractor_sdk::programs::repository_directories as repositories;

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
    fn a_ruby_inside_the_repository_is_passed_over() {
        let scratch = crate::program::tests::scratch("interpreter");
        let repository = scratch.join("repository");
        let tools = scratch.join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        // As the platform names a program: `ruby.exe` on Windows, which the search tries for `ruby`.
        let file = format!("ruby{}", std::env::consts::EXE_SUFFIX);
        script(&repository.join("bin").join(&file));
        script(&tools.join(&file));
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("ruby", path.to_str(), &repositories).unwrap(), tools.join(&file));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("ruby", only.to_str(), &repositories).is_err());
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
    // a ruby in either is passed over, though neither is under the directories given.
    #[cfg(unix)]
    #[test]
    fn a_ruby_in_another_worktree_of_the_repository_is_passed_over() {
        let base = crate::program::tests::scratch("worktrees");
        let (main, linked, tools) = (base.join("main"), base.join("linked"), base.join("tools"));
        fs::create_dir_all(&main).unwrap();
        fs::write(main.join("notes.txt"), "notes\n").unwrap();
        git(&main, &["init", "-q"]);
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-qm", "one"]);
        git(&main, &["worktree", "add", "-q", &linked.to_string_lossy()]);
        for directory in [main.join("bin"), linked.join("bin"), tools.clone()] {
            fs::create_dir_all(&directory).unwrap();
            script(&directory.join("ruby"));
        }
        let path = std::env::join_paths([linked.join("bin"), main.join("bin"), tools.clone()]).unwrap();
        // The linked worktree examined: the main checkout's `bin` is passed over too.
        let examined = [linked.canonicalize().unwrap()];
        assert_eq!(resolve("ruby", path.to_str(), &examined).unwrap(), tools.join("ruby"));
        // The main checkout examined: the linked worktree's `bin` is passed over too.
        let examined = [main.canonicalize().unwrap()];
        assert_eq!(resolve("ruby", path.to_str(), &examined).unwrap(), tools.join("ruby"));
    }

    // A relative directory of PATH is never searched, though it names a directory outside the repository.
    #[cfg(unix)]
    #[test]
    fn a_relative_path_entry_is_passed_over_even_when_it_names_a_directory_outside_the_repository() {
        let base = crate::program::tests::scratch("relative-entry");
        let repository = base.join("repository");
        fs::create_dir_all(&repository).unwrap();
        fs::create_dir_all(base.join("tools")).unwrap();
        script(&base.join("tools/ruby"));
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.components().skip(1) {
            relative.push("..");
        }
        let relative = relative.join(base.join("tools").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("ruby").is_file());
        let repositories = [repository.clone()];
        let error = resolve("ruby", relative.to_str(), &repositories).unwrap_err();
        assert_eq!(format!("{error:#}"), "ruby isn't on PATH");
        let absolute = base.join("tools");
        assert_eq!(resolve("ruby", absolute.to_str(), &repositories).unwrap(), absolute.join("ruby"));
    }

    // On Windows a batch file of the interpreter's name earlier on PATH is passed over for the `.exe`.
    #[cfg(windows)]
    #[test]
    fn a_batch_file_of_the_interpreters_name_is_passed_over_for_its_exe() {
        let scratch = crate::program::tests::scratch("batch-shim");
        let (shims, tools) = (scratch.join("shims"), scratch.join("tools"));
        fs::create_dir_all(&shims).unwrap();
        fs::create_dir_all(&tools).unwrap();
        fs::write(shims.join("ruby.cmd"), "@exit /b 1\r\n").unwrap();
        fs::write(tools.join("ruby.exe"), "").unwrap();
        let path = std::env::join_paths([shims, tools.clone()]).unwrap();
        assert_eq!(resolve("ruby", path.to_str(), &[]).unwrap(), tools.join("ruby.exe"));
    }
}
