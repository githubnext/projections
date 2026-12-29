//! Stopping a build's processes, and finding the program its command names.

#[cfg(windows)]
use std::process::{Command, Stdio};

/// Stops a build's whole process group at once, whatever it does with a request to stop.
pub(super) fn kill_forcefully(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    kill(pid);
}

/// The program `name` names, found as the runner finds any program it starts ([`crate::runtime::located`]): on Windows
/// a bare `npm` or `pnpm`, a `.cmd` script, is found on `path` with its extension, never in `excluded` (the repository
/// and the build's directory) or a relative directory.
pub(crate) fn program(name: &str, path: Option<&std::ffi::OsStr>, excluded: &[&std::path::Path]) -> std::io::Result<String> {
    crate::runtime::located(name, path, excluded)
}

pub(super) fn kill(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/pid", &pid.to_string(), "/t", "/f"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::program;
    use std::fs;

    #[test]
    fn a_builds_bare_program_is_found_as_the_runner_finds_any_never_in_the_repository() {
        let scratch = tempfile::tempdir().unwrap();
        let (root, machine) = (scratch.path().join("repository"), scratch.path().join("machine"));
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(&machine).unwrap();
        fs::write(root.join("bin").join("npm.cmd"), "").unwrap();
        fs::write(machine.join("npm.cmd"), "").unwrap();
        let both = std::env::join_paths([root.join("bin"), machine.clone()]).unwrap();
        let found = program("npm", Some(&both), &[&root]).unwrap();
        assert_eq!(found, machine.join("npm.cmd").to_string_lossy());
        let planted = std::env::join_paths([root.join("bin")]).unwrap();
        assert!(program("npm", Some(&planted), &[&root]).is_err());
    }
}
