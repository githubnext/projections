//! A failed helper's diagnosis, reported as spring-di's own error.
//!
//! The helper starts the application, whose logging and stack traces fill its
//! stderr before the helper can say why the application context failed, so it
//! writes its diagnosis last, on the line after [`FAILURE_MARKER`]: there it
//! survives the SDK keeping only the end of a long stderr. The extractor then
//! reports that diagnosis as its own error, not as what the `java` tool said.
//! The diagnosis quotes the application's exceptions, which can hold what it
//! read from its configuration, so it is the failure's first error, which the
//! run's log shows, under a summary of the extractor's own, which shared
//! diagnostics show.
//! The SDK writes an extractor's error first, before the diagnostics of the
//! steps that succeeded (the build's output), and a failure summary shows an
//! extractor's own report, so neither the application's output nor the
//! build's can stand in for it.

use crate::constants::{FAILURE_MARKER, HELPER_FAILED};
use projections_extractor_sdk::{Diagnostic, Failed, Failure, fail};

/// `error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
/// error that already reports a failure is kept, so the more precise summary wins
/// (.decisions/0034-failure-summaries-are-the-sdks-words.md).
pub(crate) fn failing(summary: &str, path: Option<&str>, error: anyhow::Error) -> anyhow::Error {
    // A failure added as context is found by the error, not by its chain.
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let mut first = Diagnostic::new(format!("{error:#}"));
    if let Some(path) = path {
        first = first.at(path, None);
    }
    fail(summary, Some(first))
}

/// `error`, or the diagnosis its failed helper wrote ([`diagnosis`]) when it
/// wrote one.
pub(crate) fn diagnosed(error: anyhow::Error) -> anyhow::Error {
    let written = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<Failure>())
        .and_then(|failure| diagnosis(&String::from_utf8_lossy(&failure.stderr)).map(str::to_owned));
    match written {
        Some(diagnosis) => fail(HELPER_FAILED, Some(Diagnostic::new(diagnosis))),
        None => error,
    }
}

/// The helper's diagnosis in its `stderr`: the first line written after its
/// last [`FAILURE_MARKER`], whatever the application wrote before or after it.
fn diagnosis(stderr: &str) -> Option<&str> {
    let (_, after) = stderr.rsplit_once(FAILURE_MARKER)?;
    after.lines().map(str::trim).find(|line| !line.is_empty())
}
