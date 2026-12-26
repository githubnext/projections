//! The built-in's failures, as it reports them ([`fail`]): a summary in its own words of what went wrong and what to do,
//! shared where others read it, and the error itself as the first error's message, which stays in the run's log
//! (.decisions/0034-failure-summaries-are-the-sdks-words.md).

use projections_extractor_ruby_support::SyntaxError;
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

/// `error`, parsing the Ruby at `path`, reported as failing for `summary`: at the line a syntax error names.
pub(crate) fn unparsed(summary: &str, path: &str, error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<SyntaxError>() {
        Some(syntax) => fail(
            summary,
            Some(Diagnostic::new(&syntax.message).at(&syntax.path, Some(syntax.line as u64))),
        ),
        None => failing(summary, Some(path), error),
    }
}
