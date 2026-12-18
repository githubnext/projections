//! How much memory a process holds: what the runner watches a built-in extractor's process by, so a runaway one (a
//! convention's hook, say) fails its extraction instead of exhausting the machine. On macOS, where the kernel enforces no
//! address-space limit, it is the process's physical footprint, the figure Activity Monitor shows; on Linux, its
//! resident set; on Windows, its private bytes. Only that process, never the tools it starts, which run under their own.

/// The memory `child` holds, in bytes, or `None` when it can't be read (it exited, say).
#[cfg(target_os = "macos")]
pub(crate) fn of(child: &std::process::Child) -> Option<u64> {
    let mut usage: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let status = unsafe {
        libc::proc_pid_rusage(
            child.id() as libc::c_int,
            libc::RUSAGE_INFO_V2,
            (&raw mut usage).cast::<libc::rusage_info_t>(),
        )
    };
    (status == 0).then_some(usage.ri_phys_footprint)
}

#[cfg(target_os = "linux")]
pub(crate) fn of(child: &std::process::Child) -> Option<u64> {
    // `statm`'s second field is the resident set, in pages.
    let statm = std::fs::read_to_string(format!("/proc/{}/statm", child.id())).ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    Some(pages.saturating_mul(page))
}

#[cfg(windows)]
pub(crate) fn of(child: &std::process::Child) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let read = unsafe {
        GetProcessMemoryInfo(
            child.as_raw_handle() as _,
            (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    (read != 0).then_some(counters.PrivateUsage as u64)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub(crate) fn of(_: &std::process::Child) -> Option<u64> {
    None
}

/// How often a process with a memory ceiling is measured.
const INTERVAL: std::time::Duration = std::time::Duration::from_millis(20);

/// A process's memory ceiling and where it comes from, measured every [`INTERVAL`].
pub(crate) struct Watch<'a> {
    ceiling: Option<(u64, &'a str)>,
    measured: std::time::Instant,
}

impl<'a> Watch<'a> {
    pub(crate) fn new(ceiling: Option<(u64, &'a str)>) -> Self {
        Watch {
            ceiling,
            measured: std::time::Instant::now(),
        }
    }

    /// The failure of `child`, which `name` names, once it holds more than its ceiling; none before, or without one.
    pub(crate) fn check(&mut self, child: &std::process::Child, name: impl FnOnce() -> String) -> Option<anyhow::Error> {
        let (ceiling, source) = self.ceiling?;
        if self.measured.elapsed() < INTERVAL {
            return None;
        }
        self.measured = std::time::Instant::now();
        let held = of(child)?;
        (held > ceiling).then(|| {
            anyhow::anyhow!(
                "{} held more than {} of memory and was stopped ({source})",
                name(),
                crate::runtime::limits::size_text(ceiling)
            )
        })
    }
}
