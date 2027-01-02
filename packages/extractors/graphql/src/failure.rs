//! The built-in's failures, as it reports them ([`fail`]): a summary in its own words of what went wrong and what to do,
//! shared where others read it, and the error itself as the first error's message, which stays in the run's log
//! (.decisions/0216-shared-summaries-hold-authored-words.md).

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

/// A syntax error at a line, counted from 1, which the file's diagnostic is placed at by that field, never by reading
/// its message (decision 0234). It says `line 3: expected …`.
#[derive(Debug)]
pub(crate) struct SyntaxError {
    pub(crate) line: usize,
    pub(crate) message: String,
}

impl std::fmt::Display for SyntaxError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for SyntaxError {}

/// A [`SyntaxError`] at `line`.
pub(crate) fn at_line(line: usize, message: impl Into<String>) -> anyhow::Error {
    SyntaxError {
        line,
        message: message.into(),
    }
    .into()
}
