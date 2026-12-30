//! Which interpreter parses the sources. It runs isolated and imports only its standard library, but the interpreter
//! itself must not be one the examined repository controls: a script named `python3`, or an interpreter whose
//! `pyvenv.cfg` points its standard library into the repository. So every interpreter is resolved to the file it
//! runs, through `PATH` and symlinks, before it runs, and one inside the repository is passed over or refused
//! ([`resolve`]). `projections doctor` and `explore` resolve the interpreter they ask for its version the same way.

pub use crate::constants::DEFAULT_LAUNCHERS;

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The interpreter file `program` names, found as the runner finds a program it starts without trust
/// ([`programs::search`]): an absolute path that may run outside the repository ([`programs::admissible`]), or the first
/// `program` in an absolute directory of `path` outside it. Never one in, or linking into, `repositories` (canonical
/// directories) or another place their repository holds code (its other worktrees, its main checkout, its common Git
/// directory), as named or with its links resolved; a relative directory of `path`, which names a different directory
/// from each place a caller runs, is passed over. A relative path with a separator (`.venv/bin/python`) names a file
/// inside the repository, so it is refused without looking.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let named = Path::new(program);
    if named.is_absolute() {
        let missing_outside = !named.exists()
            && !repositories
                .iter()
                .any(|repository| programs::within(named, repository, cfg!(windows)));
        if programs::admissible(named, &excluded) || missing_outside {
            return Ok(named.to_path_buf());
        }
        bail!("{program} is inside the repository, which controls what it runs; name an interpreter outside it in inputs.python");
    }
    if program.contains(['/', '\\']) {
        bail!(
            "{program} is a path inside the repository, which controls what it runs; name an interpreter on PATH (python3.12) or by its absolute path"
        );
    }
    let path = OsStr::new(path.unwrap_or_default());
    if let Some(file) = programs::search(program, path, cfg!(windows), Some(&excluded)) {
        return Ok(file);
    }
    // Why not: one of its name in an absolute directory of `path` is inside, else there is none.
    let absolute = std::env::join_paths(std::env::split_paths(path).filter(|directory| directory.is_absolute()))?;
    match programs::search(program, &absolute, cfg!(windows), None) {
        Some(file) => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs; put another on PATH or name one in inputs.python",
            file.display()
        ),
        None => bail!("{program} isn't on PATH"),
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
}
