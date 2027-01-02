//! How a bridge finds the interpreter it starts without trust (Python, Ruby, PHP, `dotnet`), and how `projections
//! doctor` finds the one it asks for its version, named on a search path by a launcher (`python3`) or by an input
//! (`python3.12`): the first file of that name in an absolute directory of the path that may run outside the examined
//! repository ([`super::admissible`], its exclusions expanded once). One rule for every name, dotted or not, so a
//! versioned name is found as a bare one is.

use super::{outside, roots, runnable};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Why [`interpreter`] found nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoInterpreter {
    /// Every file of the name that may run is in a directory kept out, the first of them here, so the message can say
    /// where it is.
    OnlyExcluded(PathBuf),
    /// No file of the name that may run is in an absolute directory of the search path.
    Missing,
}

/// The file an interpreter `program` names in each directory of a search path: on `windows` `program.exe`, unless it
/// already ends in `.exe`, as an interpreter there is an executable, never the batch file or extensionless shell script
/// a version manager's shim directory holds under its name; elsewhere `program` itself.
pub fn interpreter_file_name(program: &str, windows: bool) -> String {
    if windows && !program.to_ascii_lowercase().ends_with(".exe") {
        format!("{program}.exe")
    } else {
        program.to_owned()
    }
}

/// The interpreter `program`, a name without a directory, is on `path`: the first file named as
/// [`interpreter_file_name`] says in an absolute directory of `path`, in order, that [`super::admissible`] approves
/// outside `excluded`. A relative directory, which names a different directory from each place a program runs, is passed
/// over. When there is none, the same files that may run, with nothing excluded, say why ([`NoInterpreter`]).
pub fn interpreter(program: &str, path: &OsStr, windows: bool, excluded: &[&Path]) -> Result<PathBuf, NoInterpreter> {
    let name = interpreter_file_name(program, windows);
    // Lazy, so a lookup that succeeds stops at the first admissible file, as `search` does.
    let candidates = || {
        std::env::split_paths(path)
            .filter(|directory| directory.is_absolute())
            .map(|directory| directory.join(&name))
            .filter(|candidate| candidate.is_file())
    };
    // The excluded directories' places, expanded once for every candidate; none can be resolved, none is approved.
    let roots = roots(excluded);
    if let Some(file) = candidates().find(|file| runnable(file) && roots.as_ref().is_some_and(|roots| outside(file, roots))) {
        return Ok(file);
    }
    match candidates().find(|file| runnable(file)) {
        Some(file) => Err(NoInterpreter::OnlyExcluded(file)),
        None => Err(NoInterpreter::Missing),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    /// An empty file at `file` with `mode`.
    fn file(file: &Path, mode: u32) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_dotted_name_is_found_as_a_bare_one_is_on_either_platform() {
        let scratch = tempfile::tempdir().unwrap();
        let tools = scratch.path().join("tools");
        file(&tools.join("python3.12"), 0o755);
        file(&tools.join("python3.12.exe"), 0o755);
        let path = std::env::join_paths([&tools]).unwrap();
        assert_eq!(interpreter("python3.12", &path, false, &[]), Ok(tools.join("python3.12")));
        assert_eq!(interpreter("python3.12", &path, true, &[]), Ok(tools.join("python3.12.exe")));
        assert_eq!(interpreter("python3.12.exe", &path, true, &[]), Ok(tools.join("python3.12.exe")));
        assert_eq!(interpreter("python3.13", &path, false, &[]), Err(NoInterpreter::Missing));
    }

    #[test]
    fn on_windows_a_shim_of_the_name_without_an_extension_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let shims = scratch.path().join("shims");
        let tools = scratch.path().join("tools");
        file(&shims.join("python3"), 0o755);
        file(&tools.join("python3.exe"), 0o755);
        let path = std::env::join_paths([&shims, &tools]).unwrap();
        assert_eq!(interpreter("python3", &path, true, &[]), Ok(tools.join("python3.exe")));
    }

    #[test]
    fn one_kept_out_is_passed_over_and_named_when_it_is_the_only_one() {
        let scratch = tempfile::tempdir().unwrap();
        let repository = scratch.path().join("repository");
        let tools = scratch.path().join("tools");
        file(&repository.join("bin").join("ruby"), 0o755);
        file(&tools.join("ruby"), 0o755);
        let excluded = [repository.as_path()];
        let both = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(interpreter("ruby", &both, false, &excluded), Ok(tools.join("ruby")));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert_eq!(
            interpreter("ruby", &only, false, &excluded),
            Err(NoInterpreter::OnlyExcluded(repository.join("bin").join("ruby")))
        );
    }

    #[test]
    fn a_file_that_cannot_run_or_a_relative_directory_finds_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let tools = scratch.path().join("tools");
        file(&tools.join("php"), 0o644);
        let path = std::env::join_paths([&tools]).unwrap();
        assert_eq!(interpreter("php", &path, false, &[]), Err(NoInterpreter::Missing));
        fs::set_permissions(tools.join("php"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(interpreter("php", OsStr::new("tools"), false, &[]), Err(NoInterpreter::Missing));
    }
}
