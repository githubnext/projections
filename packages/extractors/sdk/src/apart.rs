//! Reading an extraction apart: an extractor whose input is too large to read at once, such as a grouped
//! `typescript-public-api` whose packages run out of memory read together, fails asking to be run again reading its
//! parts one at a time, and the runner runs it once more so, with a fresh timeout of the same size
//! (docs/contracts/extractors.md#reading-apart). Each part it begins is announced on stderr, so a run that still runs
//! out of time says which part it was reading.

use crate::{Diagnostic, Failed, fail};

/// The code of a failure's first diagnostic (`failure.first.code`) asking the runner to run the extractor again,
/// reading apart.
pub const RETRY_APART: &str = "retry-apart";
/// The variable the runner sets, to `1`, when it runs an extractor again reading apart.
pub const READ_APART: &str = "PROJECTIONS_READ_APART";
/// What starts the stderr line announcing a part an extractor reading apart begins.
const READING_PART: &str = "Reading apart: ";

/// Whether the runner is running this extractor again reading apart ([`READ_APART`]).
pub fn reading_apart() -> bool {
    std::env::var_os(READ_APART).is_some_and(|value| value == "1")
}

/// The error asking the runner to run the extractor again reading apart, for `summary`: why it can't read at once.
pub fn retry_apart(summary: impl Into<String>) -> anyhow::Error {
    fail(
        summary,
        Some(Diagnostic::new("Read its parts one at a time instead").code(RETRY_APART)),
    )
}

/// Whether a reported failure asks to be run again reading apart.
pub fn asks_to_read_apart(failed: &Failed) -> bool {
    failed.first.as_ref().and_then(|first| first.code.as_deref()) == Some(RETRY_APART)
}

/// Announces on stderr that the extractor begins reading `part` (a tsconfig, say), `index` of `count` from 1.
pub fn announce_part(part: &str, index: usize, count: usize) {
    eprintln!("{READING_PART}{part} ({index} of {count})");
}

/// `stderr` without the lines announcing parts ([`announce_part`]): progress, never a reason a run failed.
pub fn without_announcements(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|line| !line.starts_with(READING_PART))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The last part `stderr` announces the extractor began reading ([`announce_part`]).
pub fn last_part(stderr: &str) -> Option<&str> {
    stderr.lines().rev().find_map(|line| line.strip_prefix(READING_PART))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_asking_to_read_apart_is_recognised_and_the_last_part_named() {
        let error = retry_apart("Out of memory");
        let failed = error.downcast_ref::<Failed>().unwrap();
        assert!(asks_to_read_apart(failed));
        assert!(!asks_to_read_apart(&Failed {
            summary: "Other".into(),
            first: Some(Diagnostic::new("x").code("TS2353")),
            words: Vec::new(),
        }));
        let stderr = "noise\nReading apart: a/tsconfig.json (1 of 2)\nwarning\nReading apart: b/tsconfig.json (2 of 2)\nmore\n";
        assert_eq!(last_part(stderr), Some("b/tsconfig.json (2 of 2)"));
        assert_eq!(last_part("nothing"), None);
        assert_eq!(without_announcements(stderr), "noise\nwarning\nmore");
    }
}
