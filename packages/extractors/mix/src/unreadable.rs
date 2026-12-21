//! A line of a lockfile or manifest that isn't what it should be, kept with its number so the failure is located there.

/// A line of the text that isn't what it should be: its number and what's wrong with it (`line 4: …`).
#[derive(Debug)]
pub(crate) struct Unreadable {
    pub(crate) line: usize,
    pub(crate) problem: String,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for Unreadable {}

/// The error for `problem` at `line`.
pub(crate) fn unreadable(line: usize, problem: impl Into<String>) -> anyhow::Error {
    Unreadable {
        line,
        problem: problem.into(),
    }
    .into()
}
