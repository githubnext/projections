//! Which Python runs a built-in's program: the first launcher found on `PATH`, resolved to the file it runs before it
//! runs ([`resolve`]).

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::PathBuf;

/// The launchers tried in order, as Python 3 is called on each platform: `python3` on macOS and Linux, `python` or the
/// `py -3` launcher on Windows.
pub const DEFAULT_LAUNCHERS: [&[&str]; 3] = [&["python3"], &["python"], &["py", "-3"]];

/// The first file named `program` on `path`, found as the runner finds a program ([`programs::search`]): never in a
/// relative directory of `path`, which names a different directory from each place a program runs.
pub fn resolve(program: &str, path: Option<&str>) -> Result<PathBuf> {
    let path = OsStr::new(path.unwrap_or_default());
    // On Windows an interpreter is an `.exe`, never a batch file of its name earlier on `PATH` (a version manager's
    // shim), which the bridge doesn't start and `projections doctor` never asks its version.
    let name = if cfg!(windows) && programs::is_bare(program) {
        format!("{program}.exe")
    } else {
        program.to_owned()
    };
    match programs::search(&name, path, cfg!(windows), Some(&[])) {
        Some(file) => Ok(file),
        None => bail!("{program} isn't on PATH"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A script at `file` that may run.
    #[cfg(unix)]
    fn script(file: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(file, "#!/bin/sh\n").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_relative_path_entry_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        fs::create_dir_all(base.join("tools")).unwrap();
        script(&base.join("tools/python3"));
        // `tools`, named relative to this process's directory.
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.components().skip(1) {
            relative.push("..");
        }
        let relative = relative.join(base.join("tools").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("python3").is_file());
        let error = resolve("python3", relative.to_str()).unwrap_err();
        assert_eq!(format!("{error:#}"), "python3 isn't on PATH");
        // As an absolute directory, it is found.
        let absolute = base.join("tools");
        assert_eq!(resolve("python3", absolute.to_str()).unwrap(), absolute.join("python3"));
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
        assert_eq!(resolve("python3", path.to_str()).unwrap(), second.join("python3"));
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
        assert_eq!(resolve("python3", path.to_str()).unwrap(), tools.join("python3.exe"));
    }
}
