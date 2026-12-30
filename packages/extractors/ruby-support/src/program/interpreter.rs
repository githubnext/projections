//! Which Ruby runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `ruby` it puts on `PATH`, or a Ruby its version manager's files in the repository point at. The launcher is
//! resolved to the file it runs, through `PATH` and symlinks, before it runs, and one inside the repository is passed
//! over ([`resolve`]). The same rule as python-support's, kept beside it so each interim bridge is deleted on its own.

use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// The launcher, as Ruby is called on every platform: `ruby` (`ruby.exe` on Windows).
pub const LAUNCHER: &str = "ruby";

/// The first file named `program` on `path` outside `repositories` (canonical directories). One inside, or linking into
/// one, is passed over, so a Ruby the repository holds never runs.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    resolve_from(program, path, repositories, &std::env::current_dir()?)
}

/// [`resolve`], with `path`'s relative directories found from `base`: the file is checked and returned as an absolute
/// path, so it is the one that runs from any directory, such as the project's.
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

/// Whether `file`, as it is named, as its directory resolves through links (a checkout reached through a link to it,
/// whose virtual environment links its interpreter out of it) or as it resolves itself, is inside one of `repositories`.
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

/// Every file named `program` (or, on Windows, `program.exe`) in the directories of `path`, in order, a relative
/// directory found from `base`.
fn on_path(program: &str, path: Option<&str>, base: &Path) -> Vec<PathBuf> {
    let mut names = vec![program.to_owned()];
    let executable = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    if executable != program {
        names.push(executable);
    }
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
        script(&repository.join("bin/ruby"));
        script(&tools.join("ruby"));
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("ruby", path.to_str(), &repositories).unwrap(), tools.join("ruby"));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("ruby", only.to_str(), &repositories).is_err());
    }
}
