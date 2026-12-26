//! The built-in's failures, as it reports them ([`fail`]): a summary in its own words of what went wrong and what to do,
//! shared where others read it, and the error itself as the first error's message, which stays in the run's log
//! (.decisions/0034-failure-summaries-are-the-sdks-words.md).

use projections_extractor_sdk::{Diagnostic, Failed, fail};
use std::fmt;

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

/// Why a source can't be read or parsed, at a line of it: `Cannot parse Broken.java at line 2: unclosed string`.
#[derive(Debug)]
pub(crate) struct Unreadable {
    /// `read` for a token the lexer can't read, `parse` for a declaration the parser can't.
    pub(crate) step: &'static str,
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) message: String,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Cannot {} {} at line {}: {}",
            self.step, self.path, self.line, self.message
        )
    }
}

impl std::error::Error for Unreadable {}

/// The failure of a source that maps entities but doesn't parse, for `error`: located at the line [`Unreadable`] names.
pub(crate) fn unparsed(error: anyhow::Error) -> anyhow::Error {
    const SUMMARY: &str = "A JPA source doesn't parse: fix its syntax, or leave it out with inputs.exclude";
    match error.chain().find_map(|cause| cause.downcast_ref::<Unreadable>()) {
        Some(unreadable) => fail(
            SUMMARY,
            Some(Diagnostic::new(&unreadable.message).at(&unreadable.path, Some(unreadable.line as u64))),
        ),
        None => failing(SUMMARY, None, error),
    }
}
