//! The extractor process groups a run starts in a leased workspace, recorded in its slot while they run: a group
//! outlives a CLI killed with SIGKILL on Unix, so the next lease of the slot stops any a killed run left there before
//! reusing it. A run records only the groups it opts in at their spawn ([`super::Group::record_in`]). On Windows the job
//! closed with the CLI already stopped them.

#[cfg(unix)]
use super::DRAIN_BOUND;
#[cfg(unix)]
use super::processes::{boot, exited, started};
#[cfg(unix)]
use anyhow::{Context, Result, bail};
#[cfg(unix)]
use std::{fs, path::Path, time::Duration, time::Instant};

/// Marks a slot while a run starts a process there, until its group is recorded, naming the boot: found by the next
/// lease in the same boot, a run died in between, and what it started may still be running there unrecorded.
#[cfg(unix)]
pub(super) const STARTING: &str = "starting";

/// The suffix of a record being written, whose leader's start may be cut short.
#[cfg(unix)]
const PARTIAL: &str = ".partial";

/// Makes `directory` the private place a slot's groups are recorded, if it isn't yet, and checks it is.
#[cfg(unix)]
pub(super) fn prepare(directory: &Path) -> Result<()> {
    crate::cache::private_directory(directory)?;
    trusted(directory)
}

/// Fails unless `directory` is a directory of this user's that no one else can write, never a link: only then are the
/// records in it this user's runs'.
#[cfg(unix)]
fn trusted(directory: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(directory)?;
    if !metadata.is_dir() || metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
        bail!(
            "{} isn't a directory only you can use, so the process records in it can't be trusted. Once you've checked \
             nothing an interrupted run started is still running in that workspace, remove it and run again.",
            directory.display()
        );
    }
    Ok(())
}

/// Marks `directory` while a group is started there ([`STARTING`]).
#[cfg(unix)]
pub(super) fn starting(directory: &Path) -> Result<()> {
    fs::write(directory.join(STARTING), boot().unwrap_or_default())?;
    Ok(())
}

/// Records the group `pid` in `directory`, returning the record.
#[cfg(unix)]
pub(super) fn record(directory: &Path, pid: u32) -> Result<std::path::PathBuf> {
    // Written aside and renamed, so a whole record is never read half-written.
    let staged = directory.join(format!("{pid}{PARTIAL}"));
    let record = directory.join(pid.to_string());
    fs::write(&staged, started(pid).unwrap_or_default())?;
    fs::rename(&staged, &record).with_context(|| format!("Cannot record the process group {pid} in {}", directory.display()))?;
    Ok(record)
}

/// Stops each process group recorded in `directory` that a run left running, so a lease can reuse the slot, and
/// removes the records. A group whose identity can't be confirmed, or that can't be stopped, fails it.
#[cfg(unix)]
pub(crate) fn reclaim(directory: &Path) -> Result<()> {
    match fs::symlink_metadata(directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        _ => trusted(directory)?,
    }
    let mut starting = None;
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if name == STARTING {
            starting = Some(path);
            continue;
        }
        let group = name
            .trim_end_matches(PARTIAL)
            .parse::<u32>()
            .ok()
            .filter(|pid| *pid > 1 && i32::try_from(*pid).is_ok());
        if let Some(pid) = group {
            let recorded = fs::read_to_string(&path)?;
            settle(directory, &path, pid, &Recorded::read(&recorded, !name.ends_with(PARTIAL)))?;
        }
        fs::remove_file(&path)?;
    }
    if let Some(path) = starting {
        // Nothing a run started in another boot survives it.
        let marked = fs::read_to_string(&path)?;
        let marked = marked.trim();
        if matches!(boot(), Some(now) if !marked.is_empty() && marked != now) {
            fs::remove_file(&path)?;
        } else {
            bail!(
                "An interrupted run stopped while it started a process in the workspace {}, so that process may still \
                 be running there. Once you've checked nothing that run started is still running, remove {} and run \
                 again.",
                workspace(directory),
                path.display()
            );
        }
    }
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn reclaim(_directory: &std::path::Path) -> anyhow::Result<()> {
    Ok(())
}

/// What a record says of its group's leader: the boot it started in and when, as [`started`] names them.
#[cfg(unix)]
struct Recorded<'a> {
    /// The boot, once written whole: it comes first, ended by `/`.
    boot: Option<&'a str>,
    /// The leader's start, boot included, from a record written whole.
    started: Option<&'a str>,
}

#[cfg(unix)]
impl<'a> Recorded<'a> {
    fn read(text: &'a str, whole: bool) -> Self {
        let text = text.trim();
        Self {
            boot: text.split_once('/').map(|(boot, _)| boot),
            started: Some(text).filter(|text| whole && text.contains('/')),
        }
    }
}

/// Stops the group `pid` a record at `path` names, if it is still the group a run left, so its record can go.
#[cfg(unix)]
fn settle(directory: &Path, path: &Path, pid: u32, recorded: &Recorded<'_>) -> Result<()> {
    // Nothing a run started in another boot survives it.
    if let (Some(then), Some(now)) = (recorded.boot, boot())
        && then != now
    {
        return Ok(());
    }
    // This run has the leader's ID, which is never reused while its group exists: the group ended.
    if pid == std::process::id() {
        return Ok(());
    }
    let unconfirmed = || {
        anyhow::anyhow!(
            "An interrupted run may have left process group {pid} running in the workspace {}, and Projections can't \
             confirm the group is that run's, so it won't stop it. Once you've checked nothing that run started is \
             still running, remove {} and run again.",
            workspace(directory),
            path.display()
        )
    };
    match (started(pid), recorded.started) {
        (Some(now), Some(then)) if now == then => {
            ensure_not_own(pid)?;
            // Frozen, then confirmed again, so the group killed is the one whose leader was checked.
            unsafe { libc::kill(-(pid as i32), libc::SIGSTOP) };
            if started(pid).as_deref() != Some(then) {
                unsafe { libc::kill(-(pid as i32), libc::SIGCONT) };
                return if gone(pid) { Ok(()) } else { Err(unconfirmed()) };
            }
            stop(pid, then).with_context(|| {
                format!(
                    "Cannot stop process group {pid}, which an interrupted run left running in the workspace {}",
                    workspace(directory)
                )
            })
        }
        // Another process has the leader's ID, which is never reused while its group exists: the group ended.
        (Some(_), Some(_)) => Ok(()),
        _ if gone(pid) => Ok(()),
        _ => Err(unconfirmed()),
    }
}

/// Whether nothing in the group `pid` runs any longer: it ended, or all its members exited, left unreaped. Never signals
/// it.
#[cfg(unix)]
fn gone(pid: u32) -> bool {
    ended(pid) || exited(pid)
}

/// Fails for the group this CLI is in, which it never signals.
#[cfg(unix)]
fn ensure_not_own(pid: u32) -> Result<()> {
    if i32::try_from(pid).is_ok_and(|pid| pid == unsafe { libc::getpgrp() }) {
        bail!("Process group {pid}, recorded as an interrupted run's, is this run's own; it is never stopped");
    }
    Ok(())
}

/// Stops the group `pid` whose leader started `then`, signalling it until it is empty (a member mid-fork can miss one
/// signal), within [`DRAIN_BOUND`]. Its leader is checked before every signal: while it, or nothing, has the ID, the
/// group is the one confirmed, since a process ID is never reused while its group is left; once another process has it,
/// the group ended. One whose members have all exited, left unreaped by a parent that never reaps (a container's first
/// process, say), is stopped: nothing in it runs.
#[cfg(unix)]
fn stop(pid: u32, then: &str) -> Result<()> {
    let start = Instant::now();
    loop {
        if started(pid).is_some_and(|now| now != then) {
            return Ok(());
        }
        unsafe { libc::kill(-(pid as i32), libc::SIGSTOP) };
        if unsafe { libc::kill(-(pid as i32), libc::SIGKILL) } != 0 {
            let error = std::io::Error::last_os_error();
            match error.raw_os_error() {
                Some(libc::ESRCH) => return Ok(()),
                Some(libc::EPERM) => {}
                _ => return Err(error.into()),
            }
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

/// The workspace whose slot holds the records in `directory`.
#[cfg(unix)]
fn workspace(directory: &Path) -> String {
    directory.parent().unwrap_or(directory).display().to_string()
}

/// Whether no process is left in the group `pid`, waiting within [`DRAIN_BOUND`] for exited ones to be reaped.
#[cfg(unix)]
fn ended(pid: u32) -> bool {
    let start = Instant::now();
    loop {
        if unsafe { libc::kill(-(pid as i32), 0) } != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
            return true;
        }
        if start.elapsed() > DRAIN_BOUND {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;
