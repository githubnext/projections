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
