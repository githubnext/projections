//! The threads that carry a process's pipes, joined within a bound of the process's end.

use std::{
    thread,
    time::{Duration, Instant},
};

use anyhow::{Result, anyhow};

/// Joins the thread reading or writing one of `shown`'s pipes (`pipe`, `panicked` saying what a panic in it means) by
/// `deadline`, the runtime's `READER_BOUND` after the process and every one in its group ended. A pipe still open then
/// is held by a process outside the group, such as a daemon it started or a credential helper, which could keep it open
/// forever: the run fails, saying so, rather than wait. The thread is left to end when that process does.
fn joined<T>(handle: thread::JoinHandle<T>, deadline: Instant, shown: &str, (pipe, panicked): (&str, &str)) -> Result<T> {
    while !handle.is_finished() {
        if Instant::now() >= deadline {
            return Err(anyhow!(
                "{shown} ended, but its {pipe} stayed open: a process it started outside its process group (a daemon, a \
                 credential helper) still holds it, so the run stopped waiting for it"
            ));
        }
        thread::sleep(Duration::from_millis(5));
    }
    handle.join().map_err(|_| anyhow!("{panicked}"))
}

/// [`joined`], recording a pipe that stayed open, or a thread that panicked, as the run's `failure` unless it already has
/// one: a timeout or a cancellation stays what the run failed with. None when the thread didn't end by `deadline`.
pub(super) fn joined_into<T>(
    handle: thread::JoinHandle<T>,
    deadline: Instant,
    shown: &str,
    labels: (&str, &str),
    failure: &mut Option<anyhow::Error>,
) -> Option<T> {
    joined(handle, deadline, shown, labels)
        .map_err(|error| failure.get_or_insert(error))
        .ok()
}
