//! How a tool the runner ran ended, in the words every SDK uses for it.

/// How `tool`, which ended as `status` says, ended, in the words every SDK uses: `npm exited with exit code 1`, else
/// `npm was stopped by SIGKILL` ([`stopped_by`]).
pub(super) fn ended(tool: &str, status: std::process::ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("{tool} exited with exit code {code}");
    }
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return format!("{tool} was stopped by {}", stopped_by(signal));
    }
    format!("{tool} exited with {status}")
}

/// What stopped a process, said after `was stopped by`: the signal `number`'s name when the platform knows it
/// (`SIGKILL`), else `signal` and its number.
#[cfg(unix)]
pub(crate) fn stopped_by(number: i32) -> String {
    SIGNALS
        .iter()
        .find(|(signal, _)| *signal == number)
        .map_or_else(|| format!("signal {number}"), |(_, name)| (*name).to_owned())
}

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
        let error = super::super::spawn(&argv, std::path::Path::new("/"), None, &Default::default()).unwrap_err();
        error.downcast_ref::<super::super::Failure>().expect("a failure").message.clone()
    }

    #[cfg(unix)]
    #[test]
    fn a_tool_that_failed_says_its_exit_code_or_the_signal_that_stopped_it_by_name() {
        assert_eq!(ended("exit 3"), "/bin/sh exited with exit code 3");
        assert_eq!(ended("kill -KILL $$"), "/bin/sh was stopped by SIGKILL");
        assert_eq!(ended("kill -USR1 $$"), "/bin/sh was stopped by SIGUSR1");
        assert_eq!(super::stopped_by(200), "signal 200");
    }
}
