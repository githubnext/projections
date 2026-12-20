//! What the kernel says of a process (when it started and in which boot, and whether a group's members have all
//! exited), and stopping a recorded group checking its leader at each signal.

#[cfg(unix)]
use super::DRAIN_BOUND;
#[cfg(unix)]
use anyhow::{Result, bail};
#[cfg(unix)]
use std::time::{Duration, Instant};
#[cfg(target_os = "linux")]
use std::{fs, path::Path};

/// Whether every process in the group `pid` has exited and only awaits reaping, each of its threads too: never when one
/// can't be read.
#[cfg(target_os = "linux")]
pub(super) fn exited(pid: u32) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else { return false };
    let group = pid.to_string();
    for entry in entries {
        let Ok(entry) = entry else { return false };
        if entry.file_name().to_str().is_none_or(|name| name.parse::<u32>().is_err()) {
            continue;
        }
        match stat(&entry.path()) {
            Ok(Some((_, member))) if member == group => {
                let Ok(tasks) = fs::read_dir(entry.path().join("task")) else {
                    return false;
                };
                let ended = |task: std::io::Result<fs::DirEntry>| {
                    task.is_ok_and(|task| matches!(stat(&task.path()), Ok(Some((state, _))) if state == "Z" || state == "X"))
                };
                if !tasks.into_iter().all(ended) {
                    return false;
                }
            }
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    true
}

/// The state and group of the process or thread at `directory` in `/proc`, or `None` once it's reaped.
#[cfg(target_os = "linux")]
fn stat(directory: &Path) -> std::io::Result<Option<(String, String)>> {
    let stat = match fs::read_to_string(directory.join("stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    // After the command: the state, the parent and the group.
    let fields: Vec<&str> = stat[stat.rfind(')').map_or(stat.len(), |end| end + 1)..]
        .split_whitespace()
        .collect();
    match (fields.first(), fields.get(2)) {
        (Some(state), Some(group)) => Ok(Some(((*state).to_owned(), (*group).to_owned()))),
        _ => Err(std::io::Error::other("unreadable stat")),
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(super) fn exited(_pid: u32) -> bool {
    false
}

/// This boot's identity, telling a record from one made before the machine restarted.
#[cfg(target_os = "macos")]
pub(super) fn boot() -> Option<String> {
    let mut boot = [0u8; 64];
    let mut size = boot.len();
    let named = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            boot.as_mut_ptr().cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    let boot = std::ffi::CStr::from_bytes_until_nul(&boot[..size.min(boot.len())])
        .ok()?
        .to_str()
        .ok()?;
    (named == 0 && !boot.is_empty() && !boot.contains('/')).then(|| boot.to_owned())
}

#[cfg(target_os = "linux")]
pub(super) fn boot() -> Option<String> {
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    let boot = boot.trim();
    (!boot.is_empty() && !boot.contains('/')).then(|| boot.to_owned())
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
pub(super) fn boot() -> Option<String> {
    None
}

/// When the process `pid` started, in the kernel's own units since this boot, named first (`<boot>/<start>`): it tells
/// the process from a later one given the same ID, in this boot or another.
#[cfg(unix)]
pub(super) fn started(pid: u32) -> Option<String> {
    Some(format!("{}/{}", boot()?, start(pid)?))
}

#[cfg(target_os = "macos")]
fn start(pid: u32) -> Option<u64> {
    let mut usage: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let status = unsafe {
        libc::proc_pid_rusage(
            pid as libc::c_int,
            libc::RUSAGE_INFO_V2,
            (&raw mut usage).cast::<libc::rusage_info_t>(),
        )
    };
    (status == 0).then_some(usage.ri_proc_start_abstime)
}

#[cfg(target_os = "linux")]
fn start(pid: u32) -> Option<u64> {
    // The 22nd field of `stat`, the start time in clock ticks since boot; the 2nd, the command, may hold spaces.
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat[stat.rfind(')')? + 1..].split_whitespace().nth(19)?.parse().ok()
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn start(_pid: u32) -> Option<u64> {
    None
}

/// Stops the group `pid` whose leader started `then`, signalling it until it is empty (a member mid-fork can miss one
/// signal), within [`DRAIN_BOUND`]. Its leader is checked before every signal: while it, or nothing, has the ID, the
/// group is the one confirmed, since a process ID is never reused while its group is left; once another process has it,
/// the group ended. One whose members have all exited, left unreaped by a parent that never reaps (a container's first
/// process, say), is stopped: nothing in it runs.
#[cfg(unix)]
pub(super) fn stop(pid: u32, then: &str) -> Result<()> {
    let start = Instant::now();
    loop {
        if started(pid).is_some_and(|now| now != then) {
            return Ok(());
        }
        // Frozen, then its leader checked again: a group with the ID whose leader is another process isn't this one.
        let frozen = signal(pid, libc::SIGSTOP)?;
        if frozen == Signalled::Gone {
            return Ok(());
        }
        if frozen == Signalled::Sent && started(pid).is_some_and(|now| now != then) {
            unsafe { libc::kill(-(pid as i32), libc::SIGCONT) };
            return Ok(());
        }
        if frozen == Signalled::Sent && signal(pid, libc::SIGKILL)? == Signalled::Gone {
            return Ok(());
        }
        if start.elapsed() > DRAIN_BOUND {
            return if exited(pid) {
                Ok(())
            } else {
                bail!("Its processes could not be stopped")
            };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// What signalling a group did.
#[cfg(unix)]
#[derive(PartialEq)]
enum Signalled {
    Sent,
    /// No process is left in it.
    Gone,
    /// Refused: on macOS, a group of exited processes not yet reaped.
    Refused,
}

/// Sends `signal` to the group `pid`.
#[cfg(unix)]
fn signal(pid: u32, signal: libc::c_int) -> Result<Signalled> {
    if unsafe { libc::kill(-(pid as i32), signal) } == 0 {
        return Ok(Signalled::Sent);
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ESRCH) => Ok(Signalled::Gone),
        Some(libc::EPERM) => Ok(Signalled::Refused),
        _ => Err(error.into()),
    }
}
