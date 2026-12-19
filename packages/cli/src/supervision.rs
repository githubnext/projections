//! Bounded supervision of an extractor or tool process and every descendant it starts.
//!
//! On Unix the child leads a new process group, which is frozen and killed as a whole.
//! On Windows the child is created suspended, assigned to a new Job Object that kills
//! its processes when the job is terminated or its last handle closes (so even an
//! abnormally exiting CLI leaves nothing behind), and only then resumed, so no
//! descendant can start outside the job. Descendants can't break away from it.
//!
//! A group outlives a CLI killed with SIGKILL on Unix, so while a run holds a leased workspace ([`Recording`]), each
//! group it starts is recorded in the workspace's slot, and the next lease stops any an interrupted run left there
//! before reusing the slot. On Windows the closed job already stopped them.

#[cfg(not(windows))]
use anyhow::Result;
#[cfg(unix)]
use anyhow::{Context, bail};
#[cfg(not(windows))]
use std::process::{Child, Command};
#[cfg(unix)]
use std::{cell::RefCell, fs, path::Path, time::Instant};
use std::{marker::PhantomData, path::PathBuf, time::Duration};

/// How long [`Group::drain`] keeps stopping descendants before reporting a failure.
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
const DRAIN_BOUND: Duration = Duration::from_secs(2);

#[cfg(unix)]
pub(crate) struct Group {
    pid: Option<u32>,
    /// Where the group is recorded while it runs: the slot of the workspace this thread leases, marked [`STARTING`]
    /// until the group's record is.
    recording: Option<PathBuf>,
    /// The group's record there.
    record: Option<PathBuf>,
}

/// Marks a slot while a run starts a process there, until its group is recorded: found by the next lease, a run died
/// in between, and what it started may still be running there unrecorded.
#[cfg(unix)]
const STARTING: &str = "starting";

#[cfg(unix)]
impl Group {
    pub(crate) fn new() -> Result<Self> {
        let recording = RECORDINGS.with_borrow(|recordings| recordings.last().cloned());
        if let Some(directory) = &recording {
            crate::cache::private_directory(directory)?;
            fs::write(directory.join(STARTING), "")?;
        }
        Ok(Self {
            pid: None,
            recording,
            record: None,
        })
    }

    pub(crate) fn prepare(&self, command: &mut Command) {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    pub(crate) fn adopt(&mut self, child: &mut Child) -> Result<()> {
        self.pid = Some(child.id());
        let Some(directory) = self.recording.clone() else { return Ok(()) };
        match record(&directory, child.id()) {
            Ok(record) => {
                self.record = Some(record);
                let _ = fs::remove_file(directory.join(STARTING));
                Ok(())
            }
            Err(error) => {
                // Stopped, nothing of it is left unrecorded; otherwise the mark stays.
                if drain_group(child.id()).is_err() {
                    self.recording = None;
                }
                let _ = child.wait();
                Err(error)
            }
        }
    }

    /// Kills every member of the group.
    pub(crate) fn stop(&mut self, child: &mut Child) -> Result<()> {
        let Some(pid) = self.pid else { return Ok(()) };
        let result = terminate_group(pid);
        let zombie_only = result.as_ref().err().is_some_and(|error| {
            error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.raw_os_error() == Some(libc::EPERM))
        });
        if zombie_only {
            // macOS reports EPERM for a zombie-only group, including descendants that exited
            // after their parent and await reaping by init. Reap the owned leader; drain
            // then verifies, within its bound, that nothing in the group is still alive.
            child.try_wait()?;
            return Ok(());
        }
        result
    }

    /// A descendant forked while the group was being signalled can miss that signal, so
    /// keep signalling the exact group until it is empty. Zombie-only groups report EPERM
    /// on macOS until they are reaped; anything still alive after the bound is a failure.
    pub(crate) fn drain(&self) -> Result<()> {
        let Some(pid) = self.pid else { return Ok(()) };
        drain_group(pid)?;
        // Reaped: nothing of it reads the slot any longer.
        if let Some(record) = &self.record {
            let _ = fs::remove_file(record);
        }
        Ok(())
    }
}

#[cfg(unix)]
impl Drop for Group {
    /// Never started, or stopped before its record was made: nothing of it runs unrecorded.
    fn drop(&mut self) {
        if self.record.is_none()
            && let Some(directory) = &self.recording
        {
            let _ = fs::remove_file(directory.join(STARTING));
        }
    }
}

/// Signals the group `pid` until it is empty, within [`DRAIN_BOUND`].
#[cfg(unix)]
fn drain_group(pid: u32) -> Result<()> {
    let start = Instant::now();
    loop {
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
            bail!("Descendant processes of the collector could not be stopped");
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(unix)]
thread_local! {
    /// Where the groups this thread starts are recorded: the slots of the workspaces it leases, the latest last.
    static RECORDINGS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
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
    pub(crate) fn start(directory: PathBuf) -> Result<Self, anyhow::Error> {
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
fn record(directory: &Path, pid: u32) -> Result<PathBuf> {
    // Written aside and renamed, so a whole record is never read half-written.
    let staged = directory.join(format!("{pid}{PARTIAL}"));
    let record = directory.join(pid.to_string());
    fs::write(&staged, started(pid).map(|started| started.to_string()).unwrap_or_default())?;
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
            let recorded = fs::read_to_string(&path)?.trim().parse::<u64>().ok().filter(|_| whole);
            match (started(pid), recorded) {
                // Its leader, started when the record says: the group a run left.
                (Some(now), Some(then)) if now == then => drain_group(pid).with_context(|| {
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

/// When the process `pid` started, in the kernel's own units, telling it from a later process given the same ID.
#[cfg(target_os = "macos")]
fn started(pid: u32) -> Option<u64> {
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
fn started(pid: u32) -> Option<u64> {
    // The 22nd field of `stat`, the start time in clock ticks since boot; the 2nd, the command, may hold spaces.
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat[stat.rfind(')')? + 1..].split_whitespace().nth(19)?.parse().ok()
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn started(_pid: u32) -> Option<u64> {
    None
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;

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
        fs::write(&record, (started(pid).unwrap() + 1).to_string()).unwrap();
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
}

#[cfg(unix)]
fn terminate_group(pid: u32) -> Result<()> {
    // The group was created for this exact child, never selected by name or port.
    // Freeze the whole group first: on macOS a member that is mid-fork when the group is
    // killed can survive SIGKILL and outlive its group. Stopped members can't fork.
    unsafe { libc::kill(-(pid as i32), libc::SIGSTOP) };
    if unsafe { libc::kill(-(pid as i32), libc::SIGKILL) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error.into());
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) use windows::Group;

#[cfg(windows)]
mod windows {
    use anyhow::{Context, Result, bail};
    use std::os::windows::io::AsRawHandle;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation,
        JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::{CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    use super::DRAIN_BOUND;

    /// An owned handle closed on drop.
    struct Handle(HANDLE);
    // A kernel handle may be used and closed from any thread.
    unsafe impl Send for Handle {}
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    fn check(succeeded: i32, operation: &str) -> Result<()> {
        if succeeded == 0 {
            return Err(std::io::Error::last_os_error()).context(operation.to_owned());
        }
        Ok(())
    }

    pub(crate) struct Group {
        job: Handle,
    }

    impl Group {
        pub(crate) fn new() -> Result<Self> {
            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if job.is_null() {
                return Err(std::io::Error::last_os_error()).context("Create a Job Object");
            }
            let job = Handle(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
            check(
                unsafe {
                    SetInformationJobObject(
                        job.0,
                        JobObjectExtendedLimitInformation,
                        (&raw const limits).cast(),
                        size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    )
                },
                "Configure the Job Object to kill its processes on close",
            )?;
            Ok(Self { job })
        }

        pub(crate) fn prepare(&self, command: &mut Command) {
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_SUSPENDED);
        }

        /// Assigns the suspended child to the job, then resumes it.
        pub(crate) fn adopt(&mut self, child: &mut Child) -> Result<()> {
            let result = (|| {
                check(
                    unsafe { AssignProcessToJobObject(self.job.0, child.as_raw_handle() as HANDLE) },
                    "Assign the process to its Job Object",
                )?;
                resume(child.id())
            })();
            if result.is_err() {
                let _ = child.kill();
                let _ = child.wait();
            }
            result
        }

        /// Terminates every process in the job.
        pub(crate) fn stop(&mut self, _child: &mut Child) -> Result<()> {
            check(unsafe { TerminateJobObject(self.job.0, 1) }, "Terminate the Job Object")
        }

        /// Terminates the job until no process remains in it, within the bound.
        pub(crate) fn drain(&self) -> Result<()> {
            let start = Instant::now();
            loop {
                check(unsafe { TerminateJobObject(self.job.0, 1) }, "Terminate the Job Object")?;
                let mut accounting: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
                check(
                    unsafe {
                        QueryInformationJobObject(
                            self.job.0,
                            JobObjectBasicAccountingInformation,
                            (&raw mut accounting).cast(),
                            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                            std::ptr::null_mut(),
                        )
                    },
                    "Query the Job Object",
                )?;
                if accounting.ActiveProcesses == 0 {
                    return Ok(());
                }
                if start.elapsed() > DRAIN_BOUND {
                    bail!("Descendant processes of the collector could not be stopped");
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// Resumes the initial thread of a process created suspended.
    fn resume(pid: u32) -> Result<()> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error()).context("List the process threads");
        }
        let snapshot = Handle(snapshot);
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut resumed = 0;
        let mut more = unsafe { Thread32First(snapshot.0, &mut entry) } != 0;
        while more {
            if entry.th32OwnerProcessID == pid {
                let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
                if thread.is_null() {
                    return Err(std::io::Error::last_os_error()).context("Open the process thread");
                }
                let thread = Handle(thread);
                if unsafe { ResumeThread(thread.0) } == u32::MAX {
                    return Err(std::io::Error::last_os_error()).context("Resume the process thread");
                }
                resumed += 1;
            }
            more = unsafe { Thread32Next(snapshot.0, &mut entry) } != 0;
        }
        if resumed == 0 {
            bail!("The started process has no thread to resume");
        }
        Ok(())
    }
}

#[cfg(not(any(unix, windows)))]
pub(crate) struct Group;

#[cfg(not(any(unix, windows)))]
impl Group {
    pub(crate) fn new() -> Result<Self> {
        anyhow::bail!("Bounded native execution requires POSIX process groups or Windows Job Objects")
    }
    pub(crate) fn prepare(&self, _: &mut Command) {}
    pub(crate) fn adopt(&mut self, _: &mut Child) -> Result<()> {
        Ok(())
    }
    pub(crate) fn stop(&mut self, _: &mut Child) -> Result<()> {
        Ok(())
    }
    pub(crate) fn drain(&self) -> Result<()> {
        Ok(())
    }
}
