//! The built-in's failures, as it reports them ([`fail`]): a summary in its own words of what went wrong and what to do,
//! shared where others read it, and the error itself as the first error's message, which stays in the run's log
//! (.decisions/0034-failure-summaries-are-the-sdks-words.md).

use projections_extractor_sdk::{Diagnostic, Failed, fail};

/// `error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
/// error that already reports a failure is kept, so the more precise summary wins.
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

/// Whether `error` is of a tool that couldn't start, as one that isn't installed can't.
pub(crate) fn not_started(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied))
    })
}

/// The failure of the SCIP indexer's run, `error`: one that couldn't start, or one that failed.
pub(crate) fn indexer(error: anyhow::Error) -> anyhow::Error {
    let summary = if not_started(&error) {
        "The SCIP indexer couldn't start: install it, or set inputs.indexer's first argument to its executable"
    } else {
        "The SCIP indexer failed: fix what the first error says, or inputs.indexer"
    };
    failing(summary, None, error)
}

/// The repository path of `name` in the repository-relative directory `prefix` (`""` for the repository's root).
pub(crate) fn within(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}
