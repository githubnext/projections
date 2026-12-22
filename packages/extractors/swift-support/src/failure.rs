//! The Swift built-ins' failures, as they report them ([`fail`]): a summary in their own words of what went wrong and
//! what to do, shared where others read it, and the error itself as the first error's message, which stays in the run's
//! log (.decisions/0034-failure-summaries-are-the-sdks-words.md).

use projections_extractor_sdk::{Diagnostic, Failed, fail};

/// The failure of `swift package dump-package` output the Swift built-ins don't read: a Swift version whose output
/// differs.
pub const UNREAD_DUMP: &str = "swift package dump-package wrote a manifest this extractor doesn't read: try another Swift version, or report it at https://github.com/githubnext/projections/issues";

/// `error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
/// error that already reports a failure is kept, so the more precise summary wins.
pub fn failing(summary: &str, path: Option<&str>, error: anyhow::Error) -> anyhow::Error {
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
