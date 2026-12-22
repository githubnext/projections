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

/// [`failing`] for an error about the file `path` whose message starts with it (`pyproject.toml: build-system must be a
/// table`): located at `path`, its message the rest.
pub(crate) fn in_file(summary: &str, path: &str, error: anyhow::Error) -> anyhow::Error {
    let message = format!("{error:#}");
    match message.strip_prefix(path).and_then(|rest| rest.strip_prefix(": ")) {
        Some(rest) if !holds_failure(&error) => fail(summary, Some(Diagnostic::new(rest).at(path, None))),
        _ => failing(summary, Some(path), error),
    }
}

/// [`in_file`] for the TOML document `text` of `path`: one that doesn't parse is located at the line and column the
/// parser names, its message the parser's.
pub(crate) fn toml(summary: &str, path: &str, text: &str, error: anyhow::Error) -> anyhow::Error {
    let parse = error.chain().find_map(|cause| cause.downcast_ref::<::toml::de::Error>());
    let Some(parse) = parse.filter(|_| !holds_failure(&error)) else {
        return in_file(summary, path, error);
    };
    let mut first = Diagnostic::new(parse.message().trim()).at(path, None);
    if let Some(before) = parse.span().and_then(|span| text.get(..span.start)) {
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
        first = first.at(path, Some(line as u64)).column(column as u64);
    }
    fail(summary, Some(first))
}

/// Whether `error` already reports a failure.
fn holds_failure(error: &anyhow::Error) -> bool {
    // A failure added as context is found by the error, not by its chain.
    error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>())
}
