//! Which Elixir runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `elixir` it puts on `PATH`. The launcher is resolved to the file it runs, through `PATH` and symlinks, before it
//! runs, and one inside the repository is passed over ([`resolve`]).

use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// The first file named `program` on `path` outside `repositories` (canonical directories). One inside, or linking into
/// one, is passed over.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    resolve_from(program, path, repositories, &std::env::current_dir()?)
}

/// [`resolve`], with `path`'s relative directories found from `base`: the file is checked and returned as an absolute
/// path, so it is the one that runs from any directory.
fn resolve_from(program: &str, path: Option<&str>, repositories: &[PathBuf], base: &Path) -> Result<PathBuf> {
    let found = on_path(program, path, base);
    match found.iter().find(|file| !inside(file, repositories)) {
        Some(file) => Ok(file.clone()),
        None if found.is_empty() => bail!("{program} isn't on PATH"),
        None => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs",
            found[0].display()
        ),
    }
}

/// Whether `file`, as it is named, as its directory resolves through links or as it resolves itself, is inside one of
/// `repositories`.
fn inside(file: &Path, repositories: &[PathBuf]) -> bool {
    let canonical = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let directory = file
        .parent()
        .and_then(|parent| parent.canonicalize().ok())
        .zip(file.file_name())
        .map(|(parent, name)| parent.join(name));
    [Some(file.to_path_buf()), directory, Some(canonical)]
        .iter()
        .flatten()
        .any(|file| repositories.iter().any(|repository| file.starts_with(repository)))
}

/// Every file named `program` (on Windows, `program.bat`, the script Elixir installs, or `program.exe`) in the
/// directories of `path`, in order, a relative directory found from `base`.
fn on_path(program: &str, path: Option<&str>, base: &Path) -> Vec<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{program}.bat"), format!("{program}.exe")]
    } else {
        vec![program.to_owned()]
    };
    let Some(path) = path else {
        return Vec::new();
    };
    std::env::split_paths(path)
        .map(|directory| base.join(directory))
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .filter(|candidate| candidate.is_file() && runnable(candidate))
        .collect()
}

/// Whether `file` may run: on Unix, one of its execute bits is set, so a non-executable file of the name earlier on
/// `PATH` doesn't hide one that runs; elsewhere, any file.
fn runnable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.metadata().is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A script named for `program` in `directory` that may run.
    fn script(directory: &Path, program: &str) -> PathBuf {
        let file = directory.join(if cfg!(windows) {
            format!("{program}.bat")
        } else {
            program.to_owned()
        });
        fs::write(&file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        file
    }

    #[test]
    fn an_elixir_inside_the_repository_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let repository = scratch.path().join("repository");
        let tools = scratch.path().join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        script(&repository.join("bin"), "elixir");
        let machine = script(&tools, "elixir");
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("elixir", path.to_str(), &repositories).unwrap(), machine);
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("elixir", only.to_str(), &repositories).is_err());
        assert!(resolve("elixir9", path.to_str(), &repositories).is_err());
        // A link outside the repository to an Elixir inside it is passed over too.
        #[cfg(unix)]
        {
            let elsewhere = scratch.path().join("elsewhere");
            fs::create_dir_all(&elsewhere).unwrap();
            std::os::unix::fs::symlink(repository.join("bin/elixir"), elsewhere.join("elixir")).unwrap();
            let outside = std::env::join_paths([elsewhere]).unwrap();
            assert!(resolve("elixir", outside.to_str(), &repositories).is_err());
        }
    }

    #[test]
    fn a_relative_path_entry_is_checked_and_run_as_the_absolute_file_it_names() {
        let scratch = tempfile::tempdir().unwrap();
        let caller = scratch.path().canonicalize().unwrap();
        let repository = caller.join("repository");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(caller.join("tools")).unwrap();
        script(&repository.join("bin"), "elixir");
        let machine = script(&caller.join("tools"), "elixir");
        let repositories = [repository.clone()];
        assert!(resolve_from("elixir", Some("repository/bin"), &repositories, &caller).is_err());
        assert_eq!(resolve_from("elixir", Some("tools"), &repositories, &caller).unwrap(), machine);
    }
}
