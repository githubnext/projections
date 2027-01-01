//! Which Ruby runs a built-in's program: the first launcher on `PATH`, resolved to the file it runs before it runs
//! ([`resolve`]). The same rule as python-support's, kept beside it so each interim bridge is deleted on its own.

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::PathBuf;

/// The launcher, as Ruby is called on every platform: `ruby` (`ruby.exe` on Windows).
pub const LAUNCHER: &str = "ruby";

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

    // A relative directory of PATH is never searched.
    #[cfg(unix)]
    #[test]
    fn a_relative_path_entry_is_passed_over() {
        let base = crate::program::tests::scratch("relative-entry");
        fs::create_dir_all(base.join("tools")).unwrap();
        script(&base.join("tools/ruby"));
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.components().skip(1) {
            relative.push("..");
        }
        let relative = relative.join(base.join("tools").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("ruby").is_file());
        let error = resolve("ruby", relative.to_str()).unwrap_err();
        assert_eq!(format!("{error:#}"), "ruby isn't on PATH");
        let absolute = base.join("tools");
        assert_eq!(resolve("ruby", absolute.to_str()).unwrap(), absolute.join("ruby"));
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
        assert_eq!(resolve("ruby", path.to_str()).unwrap(), tools.join("ruby.exe"));
    }
}
