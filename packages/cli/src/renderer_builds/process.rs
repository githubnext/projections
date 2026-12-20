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

/// The program `name` names, as a shell would find it: on Windows a bare `npm` or `pnpm` is a `.cmd` script, which
/// starting a process doesn't look for, so the first `.exe`, else `.cmd`, on `PATH` is the program.
pub(crate) fn program(name: &str) -> String {
    #[cfg(windows)]
    if std::path::Path::new(name).extension().is_none() && !name.contains(['/', '\\']) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        for extension in ["exe", "cmd"] {
            let found = std::env::split_paths(&path)
                .map(|directory| directory.join(format!("{name}.{extension}")))
                .find(|file| file.is_file());
            if let Some(found) = found {
                return found.to_string_lossy().into_owned();
            }
        }
    }
    name.to_owned()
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
