//! The process groups a run starts in a leased workspace, recorded in its slot while they run: a group outlives a CLI
//! killed with SIGKILL on Unix, so the next lease of the slot stops any a killed run left there before reusing it. On
//! Windows the job closed with the CLI already stopped them.

#[cfg(unix)]
use super::{DRAIN_BOUND, drain_group};
#[cfg(unix)]
use anyhow::{Context, Result, bail};
#[cfg(unix)]
use std::{cell::RefCell, fs, path::Path, time::Duration, time::Instant};
use std::{marker::PhantomData, path::PathBuf};

/// Marks a slot while a run starts a process there, until its group is recorded: found by the next lease, a run died
/// in between, and what it started may still be running there unrecorded.
#[cfg(unix)]
pub(super) const STARTING: &str = "starting";

#[cfg(unix)]
thread_local! {
    /// Where the groups this thread starts are recorded: the slots of the workspaces it leases, the latest last.
    static RECORDINGS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Where a group this thread starts is recorded: the slot of the workspace it leased last, if it holds any.
#[cfg(unix)]
pub(super) fn current() -> Option<PathBuf> {
    RECORDINGS.with_borrow(|recordings| recordings.last().cloned())
}

/// While held, the process groups this thread starts are recorded in `directory`, in a leased workspace's slot, so the
/// next lease of the slot can stop any that a killed run left running there. It stays on the thread that took it.
#[derive(Debug)]
pub(crate) struct Recording {
    #[cfg_attr(not(unix), allow(dead_code))]
    directory: PathBuf,
    _thread: PhantomData<*const ()>,
}

impl Recording {
    /// Stops the groups a run left recorded in `directory` ([`reclaim`]), then records this thread's there.
    pub(crate) fn start(directory: PathBuf) -> anyhow::Result<Self> {
        #[cfg(unix)]
        {
            reclaim(&directory)?;
            RECORDINGS.with_borrow_mut(|recordings| recordings.push(directory.clone()));
        }
        Ok(Self {
            directory,
            _thread: PhantomData,
        })
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        #[cfg(unix)]
        RECORDINGS.with_borrow_mut(|recordings| {
            if let Some(index) = recordings.iter().rposition(|directory| *directory == self.directory) {
                recordings.remove(index);
            }
        });
    }
}

/// Records the group `pid` in `directory`, returning the record.
#[cfg(unix)]
pub(super) fn record(directory: &Path, pid: u32) -> Result<PathBuf> {
    // Written aside and renamed, so a whole record is never read half-written.
    let staged = directory.join(format!("{pid}{PARTIAL}"));
    let record = directory.join(pid.to_string());
    fs::write(&staged, started(pid).unwrap_or_default())?;
    fs::rename(&staged, &record).with_context(|| format!("Cannot record the process group {pid} in {}", directory.display()))?;
    Ok(record)
}

/// The suffix of a record being written, whose leader's start may be cut short.
#[cfg(unix)]
const PARTIAL: &str = ".partial";

/// Stops each process group recorded in `directory` that a run left running, so a lease can reuse the slot, and
/// removes the records. A group whose identity can't be confirmed, or that can't be stopped, fails it.
#[cfg(unix)]
pub(crate) fn reclaim(directory: &Path) -> Result<()> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let mut starting = false;
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if name == STARTING {
            starting = true;
            continue;
        }
        let whole = !name.ends_with(PARTIAL);
        let group = name
            .trim_end_matches(PARTIAL)
            .parse::<u32>()
            .ok()
            .filter(|pid| *pid > 1 && i32::try_from(*pid).is_ok());
        if let Some(pid) = group {
            let recorded = Some(fs::read_to_string(&path)?.trim().to_owned()).filter(|recorded| whole && !recorded.is_empty());
            match (started(pid), recorded) {
                // Its leader, started when the record says: the group a run left.
                (Some(now), Some(then)) if now == then => stop(pid).with_context(|| {
                    format!(
                        "Cannot stop process group {pid}, which an interrupted run left running in the workspace {}",
                        workspace(directory)
                    )
                })?,
                // Another process has the leader's ID, which is never reused while its group exists: the group ended.
                (Some(_), Some(_)) => {}
                _ if ended(pid) => {}
                _ => bail!(
                    "An interrupted run may have left process group {pid} running in the workspace {}, and Projections \
                     can't confirm the group is that run's. If it is, stop it (`kill -KILL -- -{pid}`); otherwise remove \
                     {}. Then run again.",
                    workspace(directory),
                    path.display()
                ),
            }
        }
        fs::remove_file(&path)?;
    }
    if starting {
        bail!(
            "An interrupted run stopped while it started a process in the workspace {}, so that process may still be \
             running there. Once nothing that run started is left, remove {} and run again.",
            workspace(directory),
            directory.join(STARTING).display()
        );
    }
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn reclaim(_directory: &std::path::Path) -> anyhow::Result<()> {
    Ok(())
}

/// Stops the group `pid`. One whose members have all exited, left unreaped by a parent that never reaps (a container's
/// first process, say), is stopped: nothing in it runs.
#[cfg(unix)]
fn stop(pid: u32) -> Result<()> {
    drain_group(pid).or_else(|error| if exited(pid) { Ok(()) } else { Err(error) })
}

/// Whether every process in the group `pid` has exited and only awaits reaping, each of its threads too: never when one
/// can't be read.
#[cfg(target_os = "linux")]
fn exited(pid: u32) -> bool {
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
fn exited(_pid: u32) -> bool {
    false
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

/// When the process `pid` started, in the kernel's own units since this boot, which is named too: it tells the process
/// from a later one given the same ID, in this boot or another.
#[cfg(target_os = "macos")]
fn started(pid: u32) -> Option<String> {
    let mut usage: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let status = unsafe {
        libc::proc_pid_rusage(
            pid as libc::c_int,
            libc::RUSAGE_INFO_V2,
            (&raw mut usage).cast::<libc::rusage_info_t>(),
        )
    };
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
    (status == 0 && named == 0).then(|| format!("{boot}/{}", usage.ri_proc_start_abstime))
}

#[cfg(target_os = "linux")]
fn started(pid: u32) -> Option<String> {
    // The 22nd field of `stat`, the start time in clock ticks since boot; the 2nd, the command, may hold spaces.
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks = stat[stat.rfind(')')? + 1..].split_whitespace().nth(19)?;
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{}/{ticks}", boot.trim()))
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn started(_pid: u32) -> Option<String> {
    None
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn a_record_never_stops_a_process_it_cant_confirm() {
        use std::os::unix::process::CommandExt;
        let mut other = Command::new("sleep").arg("30").process_group(0).spawn().unwrap();
        let pid = other.id();
        let slot = tempfile::tempdir().unwrap();
        let directory = slot.path().join("running");
        fs::create_dir_all(&directory).unwrap();
        let record = directory.join(pid.to_string());
        // Another process has the recorded leader's ID: the recorded group ended, and the process is left alone.
        fs::write(&record, format!("{}0", started(pid).unwrap())).unwrap();
        reclaim(&directory).unwrap();
        assert!(!record.exists());
        // So has one recorded in another boot.
        fs::write(
            &record,
            format!("another-boot/{}", started(pid).unwrap().split_once('/').unwrap().1),
        )
        .unwrap();
        reclaim(&directory).unwrap();
        assert!(!record.exists());
        // A record without its leader's start can't be confirmed: it stays, and the lease fails saying what to do.
        fs::write(&record, "").unwrap();
        let error = format!("{:#}", reclaim(&directory).unwrap_err());
        assert!(error.contains(&format!("kill -KILL -- -{pid}")), "{error}");
        assert!(record.exists());
        // A run that died starting a process left it unrecorded: the lease fails until someone says it's gone.
        fs::remove_file(&record).unwrap();
        fs::write(directory.join(STARTING), "").unwrap();
        let error = format!("{:#}", reclaim(&directory).unwrap_err());
        assert!(error.contains(&directory.join(STARTING).display().to_string()), "{error}");
        assert!(other.try_wait().unwrap().is_none());
        other.kill().unwrap();
        other.wait().unwrap();
    }

    /// Linux keeps an exited group's leader, and so its group, until its parent reaps it: here, never.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_group_left_unreaped_is_stopped() {
        use std::os::unix::process::CommandExt;
        let mut exited = Command::new("true").process_group(0).spawn().unwrap();
        let pid = exited.id();
        let slot = tempfile::tempdir().unwrap();
        let directory = slot.path().join("running");
        fs::create_dir_all(&directory).unwrap();
        let start = Instant::now();
        while fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z ")) {
            assert!(start.elapsed() < Duration::from_secs(10), "it never exited");
            std::thread::sleep(Duration::from_millis(5));
        }
        fs::write(directory.join(pid.to_string()), started(pid).unwrap()).unwrap();
        reclaim(&directory).unwrap();
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        exited.wait().unwrap();
    }
}
