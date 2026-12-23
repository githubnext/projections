//! A failed build, reported as the extractor protocol's failure report (docs/contracts/extractors.md#failures-and-warnings):
//! how many errors the compiler reported and the first, at its file, line and column relative to the project, rather
//! than the end of what SwiftPM said. SwiftPM prints each failed compiler command line, which can be longer than the end
//! of the output a failure keeps, after the compiler's errors, so that end is only `error: Build failed`.

use projections_extractor_sdk::redaction::without_credentials;
use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure, fail, slashed};
use std::collections::BTreeSet;
use std::path::Path;

/// What precedes a compiler error's message on its line, after the location.
const ERROR: &str = ": error: ";

/// The compiler's error for an `import` of a module the toolchain doesn't have, which [`MISSING_MODULE_HINT`] explains.
const MISSING_MODULE: &str = "no such module";

/// What a build whose first error is a missing module ([`MISSING_MODULE`]) adds to its summary.
const MISSING_MODULE_HINT: &str = "a module it imports isn't available with this toolchain (an Apple framework on Linux, say): guard the import with #if canImport, or extract where the module is available";

/// What a build's summary ends with otherwise.
const MAKE_IT_BUILD: &str = "make it build with this swift where extraction runs";

/// One located compiler error: `path:line:column: error: message`.
#[derive(Debug, PartialEq, Eq)]
struct CompilerError {
    /// Its file: relative to the project when it is in the project, else as the compiler said it.
    path: String,
    in_project: bool,
    line: u64,
    column: Option<u64>,
    message: String,
}

/// `error`, the failure of `swift package dump-symbol-graph` for a package in the project at `root` (as the compiler
/// sees it), reported by the compiler errors it said. All it said goes to the run's log whole
/// ([`Context::diagnose_whole`]), where the failure says the whole error is; when the compiler located an error, the
/// failure is that the build failed with how many, the first one its first error, at its file in the project. Otherwise
/// `error` is kept.
pub(crate) fn failed(cx: &Context, root: &str, error: anyhow::Error) -> anyhow::Error {
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let Some(failure) = error.chain().find_map(|cause| cause.downcast_ref::<Failure>()) else {
        return error;
    };
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&failure.stdout),
        String::from_utf8_lossy(&failure.stderr)
    );
    cx.diagnose_whole(said.trim_matches('\n'));
    let errors = errors(&said, root);
    let Some(first) = errors.first() else {
        return error;
    };
    let count = if errors.len() == 1 {
        "1 compiler error".to_owned()
    } else {
        format!("{} compiler errors", errors.len())
    };
    let advice = if first.message.starts_with(MISSING_MODULE) {
        MISSING_MODULE_HINT
    } else {
        MAKE_IT_BUILD
    };
    let diagnostic = if first.in_project {
        let located = Diagnostic::new(&first.message).at(&first.path, Some(first.line));
        match first.column {
            Some(column) => located.column(column),
            None => located,
        }
    } else {
        Diagnostic::new(format!("{}:{}: {}", first.path, first.line, first.message))
    };
    fail(format!("The package's build failed with {count}: {advice}"), Some(diagnostic))
}

/// The distinct located compiler errors in what a build said, in order, for a project at `root`.
fn errors(said: &str, root: &str) -> Vec<CompilerError> {
    let prefix = format!("{}/", root.trim_end_matches('/'));
    let mut seen = BTreeSet::new();
    said.lines()
        .filter_map(|line| parse(&plain(line), &prefix))
        // The same error can come from more than one compiler job.
        .filter(|error| seen.insert((error.path.clone(), error.line, error.column, error.message.clone())))
        .collect()
}

/// `line` without the ANSI escape sequences that color it (`ESC[1;31merror: ESC[1;39m…`), as SwiftPM colors the
/// compiler's diagnostics when its environment says the terminal can show them.
fn plain(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character != '\u{1b}' {
            text.push(character);
        } else if characters.next() == Some('[') {
            // A control sequence's parameters, up to its final character in `@`..`~`.
            for parameter in characters.by_ref() {
                if ('@'..='~').contains(&parameter) {
                    break;
                }
            }
        }
    }
    text
}

/// A located compiler error line, `path:line[:column]: error: message`, without any progress SwiftPM wrote before it
/// on the same line ([`without_progress`]), its path relative to the project when it starts with `prefix`, the
/// project's directory; `None` for any other line, SwiftPM's own unlocated `error: Build failed` included.
fn parse(line: &str, prefix: &str) -> Option<CompilerError> {
    let (location, message) = line.split_once(ERROR)?;
    let message = message.trim();
    let mut parts = location.rsplitn(3, ':');
    let (last, previous) = (parts.next()?, parts.next()?);
    let (path, line, column) = match (last.parse::<u64>(), previous.parse::<u64>()) {
        (Ok(column), Ok(line)) => (parts.next()?, line, Some(column)),
        (Ok(line), Err(_)) => (location.strip_suffix(last)?.strip_suffix(':')?, line, None),
        _ => return None,
    };
    let path = slashed(Path::new(without_progress(path)));
    if message.is_empty() || path.is_empty() {
        return None;
    }
    let (path, in_project) = match path.strip_prefix(prefix) {
        Some(relative) => (relative.to_owned(), true),
        None => (path, false),
    };
    Some(CompilerError {
        path,
        in_project,
        line,
        column,
        message: without_credentials(message).into_owned(),
    })
}

/// `path` without the progress SwiftPM can write before a compiler error on the same line (`[9 / 13] Alamofire` in
/// `[9 / 13] Alamofire/w/Source/Retrier.swift`): from where its absolute path starts after the progress.
fn without_progress(path: &str) -> &str {
    let Some((_, rest)) = path.strip_prefix('[').and_then(|progress| progress.split_once("] ")) else {
        return path.trim();
    };
    let start = (0..rest.len()).find(|at| absolute(&rest.as_bytes()[*at..])).unwrap_or(0);
    rest[start..].trim()
}

/// Whether `text` starts an absolute path: `/…`, or a Windows drive's `C:\…` or `C:/…`.
fn absolute(text: &[u8]) -> bool {
    match text {
        [b'/', ..] => true,
        [drive, b':', b'\\' | b'/', ..] => drive.is_ascii_alphabetic(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_located_compiler_errors_after_swiftpm_progress_and_not_its_own() {
        let said = concat!(
            "[9 / 13] Alamofire/w/Source/Retrier.swift:26:8: error: no such module 'Network'\n",
            "    |        `- error: no such module 'Network'\n",
            "/elsewhere/A.swift:3: \u{1b}[1;31merror: \u{1b}[1;39mexpected '}'\u{1b}[0;0m\n",
            "[10 / 13] Dep/elsewhere/A.swift:3: error: expected '}'\n",
            "error: Build failed\n",
            "/w/Source/Retrier.swift:26:8: error: no such module 'Network'\n",
            "warning: 'w': /w/Package.swift:32:45: warning: deprecated\n",
        );
        let errors = errors(said, "/w");
        let parsed: Vec<(&str, bool, u64, Option<u64>, &str)> = errors
            .iter()
            .map(|error| {
                (
                    error.path.as_str(),
                    error.in_project,
                    error.line,
                    error.column,
                    error.message.as_str(),
                )
            })
            .collect();
        assert_eq!(
            parsed,
            [
                ("Source/Retrier.swift", true, 26, Some(8), "no such module 'Network'"),
                ("/elsewhere/A.swift", false, 3, None, "expected '}'"),
            ]
        );
        assert_eq!(without_progress("[1 / 2] App C:\\w\\A.swift"), "C:\\w\\A.swift");
    }
}
