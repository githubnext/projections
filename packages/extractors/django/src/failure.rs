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

/// [`failing`] for an error about the file `path` whose message starts with it, and a line of it when it names one
/// (`shop/migrations/0002_price.py:4: unterminated string`): located there, its message the rest.
pub(crate) fn in_file(summary: &str, path: &str, error: anyhow::Error) -> anyhow::Error {
    let message = format!("{error:#}");
    let held = error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>());
    let Some(rest) = message.strip_prefix(path).and_then(|rest| rest.strip_prefix(':')).filter(|_| !held) else {
        return failing(summary, Some(path), error);
    };
    let first = match rest.split_once(": ") {
        Some((line, message)) if !line.is_empty() && line.bytes().all(|byte| byte.is_ascii_digit()) => {
            Diagnostic::new(message).at(path, line.parse().ok())
        }
        _ => Diagnostic::new(rest.trim_start()).at(path, None),
    };
    fail(summary, Some(first))
}
