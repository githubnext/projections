//! Which interpreter parses the sources. It runs isolated and imports only its standard library, but the interpreter
//! itself must not be one the examined repository controls: a script named `python3`, or an interpreter whose
//! `pyvenv.cfg` points its standard library into the repository. So every interpreter is resolved to the file it
//! runs, through `PATH` and symlinks, before it runs, and one inside the repository is passed over or refused
//! ([`resolve`]). `projections doctor` and `explore` resolve the interpreter they ask for its version the same way.

pub use crate::constants::DEFAULT_LAUNCHERS;

use anyhow::{Result, bail};
use projections_extractor_sdk::programs::{self, NoInterpreter};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The interpreter file `program` names, approved as the runner approves a program it starts without trust
/// ([`programs::admissible`]): an absolute path to a file that may run outside the repository, never a missing one, or
/// the interpreter a name without a directory finds on `path` by the SDK's rule ([`programs::interpreter`]: `program`
/// itself, on Windows `program.exe`, whether the name is dotted, `python3.12`, or not). Never one in, or linking into, `repositories` (canonical
/// directories) or another place their repository holds code (its other worktrees, its main checkout, its common Git
/// directory), as named or with its links resolved; a relative directory of `path`, which names a different directory
/// from each place a caller runs, is passed over. A relative path with a separator (`.venv/bin/python`) names a file
/// inside the repository, so it is refused without looking.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let named = Path::new(program);
    if named.is_absolute() {
        if programs::admissible(named, &excluded) {
            return Ok(named.to_path_buf());
        }
        // Admissible with nothing excluded, it fails only for being in the repository; otherwise it can't run at all,
        // and a missing one is never returned, which on Windows could start a `.exe` beside it.
        if programs::admissible(named, &[]) {
            bail!("{program} is inside the repository, which controls what it runs; name an interpreter outside it in inputs.python");
        } else {
            bail!("{program} isn't a program that can run here; name an interpreter on PATH or by its absolute path");
        }
    }
    if program.contains(['/', '\\']) {
        bail!(
            "{program} is a path inside the repository, which controls what it runs; name an interpreter on PATH (python3.12) or by its absolute path"
        );
    }
    match programs::interpreter(program, OsStr::new(path.unwrap_or_default()), cfg!(windows), &excluded) {
        Ok(file) => Ok(file),
        Err(NoInterpreter::OnlyExcluded(file)) => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs; put another on PATH or name one in inputs.python",
            file.display()
        ),
        Err(NoInterpreter::Missing) => bail!("{program} isn't on PATH"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_interpreter_inside_the_repository_is_refused_however_it_is_named() {
        let scratch = std::env::temp_dir().join(format!("python-public-api-interpreter-{}", std::process::id()));
        let repository = scratch.join("repository");
        let tools = scratch.join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        // Programs the runner would start: executable, and on Windows named with an extension it runs.
        let python3 = format!("python3{}", std::env::consts::EXE_SUFFIX);
        for file in [repository.join("bin").join(&python3), tools.join(&python3)] {
            fs::write(&file, "#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        let path = path.to_str();
        // On PATH, one in the repository is passed over; named by its absolute path or a relative one, it is refused.
        assert_eq!(resolve("python3", path, &repositories).unwrap(), tools.join(&python3));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("python3", only.to_str(), &repositories).is_err());
        assert!(resolve(repository.join("bin").join(&python3).to_str().unwrap(), None, &repositories).is_err());
        assert!(resolve("bin/python3", path, &repositories).is_err());
        // Outside it, it is found.
        let outside = std::env::join_paths([tools.clone()]).unwrap();
        assert_eq!(resolve("python3", outside.to_str(), &repositories).unwrap(), tools.join(&python3));
        assert!(resolve("python9", outside.to_str(), &repositories).is_err());
        // A missing absolute path is refused, so nothing starts in its place: even one whose `.exe` sibling, which
        // Windows would start for it, is in the repository.
        let missing = tools.join("python4");
        let error = format!("{:#}", resolve(missing.to_str().unwrap(), None, &repositories).unwrap_err());
        assert!(error.contains("isn't a program that can run here"), "{error}");
        let beside = repository.join("bin").join("python");
        fs::copy(repository.join("bin").join(&python3), beside.with_extension("exe")).unwrap();
        assert!(resolve(beside.to_str().unwrap(), None, &repositories).is_err());
        // A dotted name is found with the platform's executable suffix too, as the Python built-ins find it.
        let versioned = tools.join(format!("python3.12{}", std::env::consts::EXE_SUFFIX));
        fs::copy(tools.join(&python3), &versioned).unwrap();
        assert_eq!(resolve("python3.12", outside.to_str(), &repositories).unwrap(), versioned);
        // A relative directory on PATH, which names a directory from wherever the caller runs, is passed over, even
        // one that names the machine's from here.
        #[cfg(unix)]
        {
            let up = "../".repeat(std::env::current_dir().unwrap().components().count() - 1);
            let relative = format!(
                "{up}{}",
                tools.canonicalize().unwrap().display().to_string().trim_start_matches('/')
            );
            assert!(Path::new(&relative).join(&python3).is_file());
            assert!(resolve("python3", Some(&relative), &repositories).is_err());
        }
        // A link outside the repository to an interpreter inside it is refused too.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(repository.join("bin").join(&python3), tools.join("python")).unwrap();
            assert!(resolve("python", outside.to_str(), &repositories).is_err());
        }
        fs::remove_dir_all(&scratch).unwrap();
    }

    /// Paired with the Python SDK's `test_an_interpreter_is_the_first_that_may_run_by_the_rust_sdks_rule`, so `doctor`
    /// asks the interpreter the extractor's own lookup runs.
    #[cfg(unix)]
    #[test]
    fn a_file_of_the_name_that_cannot_run_earlier_on_path_is_passed_over() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = std::env::temp_dir().join(format!("python-api-interpreter-order-{}", std::process::id()));
        let early = scratch.join("early");
        let late = scratch.join("late");
        for (directory, mode) in [(&early, 0o644), (&late, 0o755)] {
            fs::create_dir_all(directory).unwrap();
            fs::write(directory.join("python3.12"), "#!/bin/sh\n").unwrap();
            fs::set_permissions(directory.join("python3.12"), fs::Permissions::from_mode(mode)).unwrap();
        }
        let path = std::env::join_paths([&early, &late]).unwrap();
        assert_eq!(resolve("python3.12", path.to_str(), &[]).unwrap(), late.join("python3.12"));
        fs::remove_dir_all(&scratch).unwrap();
    }
}
