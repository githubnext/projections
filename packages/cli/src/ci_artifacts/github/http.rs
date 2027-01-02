//! What GitHub answered a `gh api --include` call, read from the response's status line and body rather than from what
//! gh says about it (decision 0234).

use crate::runtime::ProcessFailure;

/// The HTTP status of the response `gh api --include` printed: the status code in its status line
/// (`HTTP/2.0 404 Not Found`). `None` when what it printed doesn't start with one.
pub(super) fn response_status(printed: &str) -> Option<u16> {
    let line = printed.lines().next()?;
    let mut parts = line.split_whitespace();
    parts.next().filter(|version| version.starts_with("HTTP/"))?;
    parts.next()?.parse().ok()
}

/// The body of the response `gh api --include` printed: what follows its headers, or all of it when it printed none.
pub(super) fn response_body(printed: &str) -> &str {
    if response_status(printed).is_none() {
        return printed;
    }
    printed
        .split_once("\r\n\r\n")
        .or_else(|| printed.split_once("\n\n"))
        .map_or("", |(_, body)| body)
}

/// Whether a failed `gh api --include` call was GitHub's 404: what it answers for a file absent on the branch it
/// reads.
pub(super) fn not_found(error: &anyhow::Error) -> bool {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<ProcessFailure>())
        .is_some_and(|failure| !failure.timed_out() && response_status(&failure.stdout()) == Some(NOT_FOUND))
}

/// The HTTP status GitHub answers for a file absent on the branch it reads.
pub(super) const NOT_FOUND: u16 = 404;
