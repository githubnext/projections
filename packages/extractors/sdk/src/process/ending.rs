//! How a tool the runner ran ended, in the words every SDK uses for it.

use crate::words::{TOOL_ENDED, TOOL_EXITED, TOOL_STOPPED, english};
use projections_engine::messages::Message;

/// How `tool`, which ended as `status` says, ended, as the SDKs' message: `npm exited with exit code 1`, else
/// `npm was stopped by SIGKILL` ([`stopped`]).
pub(crate) fn ending(tool: &str, status: std::process::ExitStatus) -> Message {
    if let Some(code) = status.code() {
        return Message::new(TOOL_EXITED).arg("tool", tool).arg("code", i64::from(code));
    }
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return stopped(tool, signal);
    }
    Message::new(TOOL_ENDED).arg("tool", tool).arg("status", status.to_string())
}

/// How `tool` ended ([`ending`]), in English and as the SDKs' messages, for its [`super::Failure`].
pub(crate) fn said(tool: &str, status: std::process::ExitStatus) -> (String, Vec<crate::StructuredMessage>) {
    let ending = ending(tool, status);
    (english(&ending), vec![(&ending).into()])
}

/// `tool`, stopped by the signal `number`: by its name when the platform knows it (`SIGKILL`), else by its number.
#[cfg(unix)]
pub(crate) fn stopped(tool: &str, number: i32) -> Message {
    let message = Message::new(TOOL_STOPPED).arg("tool", tool);
    match signal_name(number) {
        Some(name) => message.arg("by", "name").arg("signal", name),
        None => message.arg("by", "number").arg("signal", i64::from(number)),
    }
}

/// The signal `number`'s name, when the platform knows it (`SIGKILL`).
#[cfg(unix)]
fn signal_name(number: i32) -> Option<&'static str> {
    SIGNALS
        .iter()
        .chain(PLATFORM_SIGNALS)
        .find(|(signal, _)| *signal == number)
        .map(|(_, name)| *name)
}

/// The signals Darwin and the BSDs name beyond the other Unixes', as Python names them there.
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
const PLATFORM_SIGNALS: &[(i32, &str)] = &[(libc::SIGEMT, "SIGEMT"), (libc::SIGINFO, "SIGINFO")];

/// The signals Linux names beyond the other Unixes', as Python names them there: SIGSTKFLT everywhere but MIPS and SPARC.
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    not(any(target_arch = "mips", target_arch = "mips64", target_arch = "sparc", target_arch = "sparc64"))
))]
const PLATFORM_SIGNALS: &[(i32, &str)] = &[(libc::SIGPWR, "SIGPWR"), (libc::SIGSTKFLT, "SIGSTKFLT")];

/// The signals Linux names beyond the other Unixes' on MIPS and SPARC, which have no SIGSTKFLT.
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "mips", target_arch = "mips64", target_arch = "sparc", target_arch = "sparc64")
))]
const PLATFORM_SIGNALS: &[(i32, &str)] = &[(libc::SIGPWR, "SIGPWR")];

/// No signals beyond the POSIX ones elsewhere.
#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly",
        target_os = "linux",
        target_os = "android"
    ))
))]
const PLATFORM_SIGNALS: &[(i32, &str)] = &[];

/// The POSIX signals, by name.
#[cfg(unix)]
const SIGNALS: &[(i32, &str)] = &[
    (libc::SIGHUP, "SIGHUP"),
    (libc::SIGINT, "SIGINT"),
    (libc::SIGQUIT, "SIGQUIT"),
    (libc::SIGILL, "SIGILL"),
    (libc::SIGTRAP, "SIGTRAP"),
    (libc::SIGABRT, "SIGABRT"),
    (libc::SIGBUS, "SIGBUS"),
    (libc::SIGFPE, "SIGFPE"),
    (libc::SIGKILL, "SIGKILL"),
    (libc::SIGUSR1, "SIGUSR1"),
    (libc::SIGSEGV, "SIGSEGV"),
    (libc::SIGUSR2, "SIGUSR2"),
    (libc::SIGPIPE, "SIGPIPE"),
    (libc::SIGALRM, "SIGALRM"),
    (libc::SIGTERM, "SIGTERM"),
    (libc::SIGCHLD, "SIGCHLD"),
    (libc::SIGCONT, "SIGCONT"),
    (libc::SIGSTOP, "SIGSTOP"),
    (libc::SIGTSTP, "SIGTSTP"),
    (libc::SIGTTIN, "SIGTTIN"),
    (libc::SIGTTOU, "SIGTTOU"),
    (libc::SIGURG, "SIGURG"),
    (libc::SIGXCPU, "SIGXCPU"),
    (libc::SIGXFSZ, "SIGXFSZ"),
    (libc::SIGVTALRM, "SIGVTALRM"),
    (libc::SIGPROF, "SIGPROF"),
    (libc::SIGWINCH, "SIGWINCH"),
    (libc::SIGIO, "SIGIO"),
    (libc::SIGSYS, "SIGSYS"),
];

#[cfg(test)]
mod tests {
    /// The message of the [`super::super::Failure`] running `script` with `sh` ends with.
    #[cfg(unix)]
    fn ended(script: &str) -> String {
        let argv = ["/bin/sh", "-c", script].map(str::to_owned);
        let error = super::super::bounded(
            &argv,
            std::path::Path::new("/"),
            None,
            &Default::default(),
            super::super::MAX_STDOUT,
            None,
        )
        .unwrap_err();
        error.downcast_ref::<super::super::Failure>().expect("a failure").message.clone()
    }

    #[cfg(unix)]
    #[test]
    fn a_tool_that_failed_says_its_exit_code_or_the_signal_that_stopped_it_by_name() {
        assert_eq!(ended("exit 3"), "/bin/sh exited with exit code 3");
        assert_eq!(ended("kill -KILL $$"), "/bin/sh was stopped by SIGKILL");
        assert_eq!(ended("kill -USR1 $$"), "/bin/sh was stopped by SIGUSR1");
        assert_eq!(super::english(&super::stopped("/bin/sh", 200)), "/bin/sh was stopped by signal 200");
        #[cfg(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        ))]
        assert_eq!(
            [libc::SIGEMT, libc::SIGINFO].map(super::signal_name),
            [Some("SIGEMT"), Some("SIGINFO")]
        );
        #[cfg(any(target_os = "linux", target_os = "android"))]
        assert_eq!(super::signal_name(libc::SIGPWR), Some("SIGPWR"));
    }
}
