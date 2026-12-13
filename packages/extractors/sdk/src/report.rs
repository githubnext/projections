//! What an extractor reports besides its extraction: warnings that don't fail it, and, when it fails, why, in a form the
//! runner reads rather than guesses from stderr (docs/contracts/extractors.md#failures-and-warnings).
//!
//! A failed extractor writes one failure report to stdout and exits nonzero:
//! `{"protocolVersion": 0, "failure": {"summary": "…", "first": {"message": "…", "path": "src/a.ts", "line": 3}}}`.
//! Warnings travel as the extraction's (or the failure report's) `warnings`, each a [`Diagnostic`]; the runner takes
//! them off before it reads the extraction. Everything here reads leniently: a report the runner can't read is ignored,
//! never a reason to fail harder.

use serde_json::{Map, Value, json};
use std::sync::Mutex;

/// A message about the examined revision, located where the extractor knows where: the file (relative to the
/// project, `/`-separated), and line and column (from 1) in it, and the tool's code for it (`TS2353`, `CS0246`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub path: Option<String>,
    pub line: Option<u64>,
    pub column: Option<u64>,
    pub code: Option<String>,
}

impl Diagnostic {
    /// A message without a location.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    /// It, located at `line` of `path`.
    pub fn at(mut self, path: impl Into<String>, line: Option<u64>) -> Self {
        self.path = Some(path.into());
        self.line = line;
        self
    }

    /// It, located at `column` of its line.
    pub fn column(mut self, column: u64) -> Self {
        self.column = Some(column);
        self
    }

    /// It, with the tool's `code` for it.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Its JSON, as reports carry it.
    pub fn json(&self) -> Value {
        let mut value = json!({"message": self.message});
        if let Some(path) = &self.path {
            value["path"] = json!(path);
        }
        if let Some(line) = self.line {
            value["line"] = json!(line);
        }
        if let Some(column) = self.column {
            value["column"] = json!(column);
        }
        if let Some(code) = &self.code {
            value["code"] = json!(code);
        }
        value
    }

    /// One read from a report's JSON: `None` unless it has a nonempty `message`. A field of the wrong type, a line or
    /// column below 1, and text past [`MAX_TEXT_CHARS`] are left out or cut rather than failing.
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |key: &str| value[key].as_str().map(str::trim).filter(|text| !text.is_empty()).map(bounded);
        let position = |key: &str| value[key].as_u64().filter(|number| *number >= 1);
        Some(Self {
            message: text("message")?,
            path: text("path"),
            line: position("line"),
            column: position("column"),
            code: text("code"),
        })
    }

    /// Where it is, as `path:line:column` (as much of it as is known), when it names a file.
    pub fn location(&self) -> Option<String> {
        let path = self.path.as_deref()?;
        Some(match (self.line, self.column) {
            (Some(line), Some(column)) => format!("{path}:{line}:{column}"),
            (Some(line), None) => format!("{path}:{line}"),
            _ => path.to_owned(),
        })
    }
}

/// `src/app.ts:924 TS2353: Object literal …`: its location, its code and its message, as much of them as it has.
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.location(), &self.code) {
            (Some(location), Some(code)) => write!(formatter, "{location} {code}: {}", self.message),
            (Some(location), None) => write!(formatter, "{location}: {}", self.message),
            (None, Some(code)) => write!(formatter, "{code}: {}", self.message),
            (None, None) => formatter.write_str(&self.message),
        }
    }
}

/// An extractor's failure, as it reports it: a summary of what went wrong and the first error it found, located when
/// it knows where. Return it with [`fail`]; [`crate::serve`] writes it as the failure report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub summary: String,
    pub first: Option<Diagnostic>,
}

impl Failed {
    /// Its JSON, the failure report's `failure`.
    pub fn json(&self) -> Value {
        let mut value = json!({"summary": self.summary});
        if let Some(first) = &self.first {
            value["first"] = first.json();
        }
        value
    }

    /// One read from a failure report's `failure`: `None` unless it has a nonempty `summary`.
    pub fn from_json(value: &Value) -> Option<Self> {
        let summary = value["summary"].as_str().map(str::trim).filter(|text| !text.is_empty())?;
        Some(Self {
            summary: bounded(summary),
            first: Diagnostic::from_json(&value["first"]),
        })
    }
}

/// `TypeScript reported 3 errors. First: src/a.ts:9 TS2353: …`: the summary, then its first error.
impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.summary)?;
        if let Some(first) = &self.first {
            let stop = if self.summary.ends_with(['.', '!', '?', ':']) { "" } else { "." };
            write!(formatter, "{stop} First: {first}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Failed {}

/// The error for an extractor that failed for `summary`, the first error being `first`: written as its failure report
/// when it ends the extractor, so the runner names that error rather than a line of stderr.
///
/// ```
/// use projections_extractor_sdk::{Diagnostic, fail};
///
/// let error = fail("The build failed with 2 errors.", Some(Diagnostic::new("The name 'Strings' does not exist").at("src/App.cs", Some(12)).code("CS0103")));
/// assert_eq!(error.to_string(), "The build failed with 2 errors. First: src/App.cs:12 CS0103: The name 'Strings' does not exist");
/// ```
pub fn fail(summary: impl Into<String>, first: Option<Diagnostic>) -> anyhow::Error {
    Failed {
        summary: summary.into(),
        first,
    }
    .into()
}

/// A failure report: `failure`, and the `warnings` reported before it.
pub fn failure_report(failure: &Failed, warnings: &[Diagnostic]) -> Value {
    let mut report = json!({"protocolVersion": 0, "failure": failure.json()});
    if !warnings.is_empty() {
        report["warnings"] = warnings.iter().map(Diagnostic::json).collect();
    }
    report
}

/// The failure a failed process reported on `stdout`, and its warnings: `None` when `stdout` isn't a failure report.
pub fn read_failure_report(stdout: &[u8]) -> Option<(Failed, Vec<Diagnostic>)> {
    // A report is small; anything larger is an extraction or noise.
    if stdout.len() > MAX_REPORT_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(stdout).ok()?;
    if value["protocolVersion"] != 0 {
        return None;
    }
    let failure = Failed::from_json(&value["failure"])?;
    Some((failure, warnings_in(&value)))
}

/// Takes `warnings` off an extraction (or failure report) `document`, returning those it can read.
pub fn take_warnings(document: &mut Map<String, Value>) -> Vec<Diagnostic> {
    document
        .remove("warnings")
        .map(|warnings| warnings_in(&json!({"warnings": warnings})))
        .unwrap_or_default()
}

/// The readable `warnings` of `document`, at most [`MAX_WARNINGS`].
fn warnings_in(document: &Value) -> Vec<Diagnostic> {
    document["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Diagnostic::from_json)
        .take(MAX_WARNINGS)
        .collect()
}

/// The warnings an extractor reported, in order: at most [`MAX_WARNINGS`].
#[derive(Debug, Default)]
pub(crate) struct Warnings(Mutex<Vec<Diagnostic>>);

impl Warnings {
    /// Keeps `warning`, unless [`MAX_WARNINGS`] are kept already.
    pub(crate) fn push(&self, warning: Diagnostic) {
        let mut warnings = self.0.lock().expect("warnings lock");
        if warnings.len() < MAX_WARNINGS {
            warnings.push(warning);
        }
    }

    pub(crate) fn list(&self) -> Vec<Diagnostic> {
        self.0.lock().expect("warnings lock").clone()
    }
}

/// A tool's failure as the tool reported it, when it wrote a failure report on stdout (a helper speaking the extractor
/// protocol, as the Node helper does): its [`Failed`], with its warnings reported to `cx` and its stderr kept as
/// diagnostics. Any other error as it is.
pub(crate) fn reported_by_tool(cx: &crate::Context, error: anyhow::Error) -> anyhow::Error {
    let Some(failure) = error.downcast_ref::<crate::Failure>() else {
        return error;
    };
    let Some((failed, warnings)) = read_failure_report(&failure.stdout) else {
        return error;
    };
    cx.diagnose(&String::from_utf8_lossy(&failure.stderr));
    for warning in warnings {
        cx.warn(warning);
    }
    failed.into()
}

/// `text`, cut to [`MAX_TEXT_CHARS`] characters with an ellipsis.
fn bounded(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The most warnings one extraction reports; the rest are dropped.
pub const MAX_WARNINGS: usize = 20;
/// The most characters a summary, message, path or code keeps: a reason is one line someone reads.
const MAX_TEXT_CHARS: usize = 1000;
/// The most bytes a failure report may take on stdout.
const MAX_REPORT_BYTES: usize = 256 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_reads_as_its_summary_then_its_first_located_error() {
        let first = Diagnostic::new("Object literal may only specify known properties")
            .at("src/plugins/build.ts", Some(924))
            .code("TS2353");
        let failed = Failed {
            summary: "TypeScript reported 12 errors in the sources it reads".into(),
            first: Some(first),
        };
        assert_eq!(
            failed.to_string(),
            "TypeScript reported 12 errors in the sources it reads. First: src/plugins/build.ts:924 TS2353: Object literal may only specify known properties"
        );
        let report = failure_report(&failed, &[Diagnostic::new("slow")]);
        let (read, warnings) = read_failure_report(report.to_string().as_bytes()).expect("a report");
        assert_eq!((read, warnings), (failed, vec![Diagnostic::new("slow")]));
    }

    #[test]
    fn what_isnt_a_failure_report_is_none_and_bad_fields_are_left_out() {
        assert_eq!(read_failure_report(b"not json"), None);
        assert_eq!(read_failure_report(br#"{"protocolVersion":0,"schema":"graph/v0"}"#), None);
        assert_eq!(read_failure_report(br#"{"protocolVersion":0,"failure":{"summary":"  "}}"#), None);
        let (failed, _) =
            read_failure_report(br#"{"protocolVersion":0,"failure":{"summary":"It failed","first":{"message":"x","line":0,"path":7}}}"#)
                .expect("a report");
        assert_eq!(failed.first, Some(Diagnostic::new("x")));
        assert_eq!(failed.to_string(), "It failed. First: x");
    }

    #[test]
    fn warnings_come_off_an_extraction() {
        let mut document = json!({"protocolVersion": 0, "warnings": [{"message": "a", "path": "x.ts", "line": 2}, {"message": ""}]});
        let warnings = take_warnings(document.as_object_mut().expect("an object"));
        assert_eq!(warnings, vec![Diagnostic::new("a").at("x.ts", Some(2))]);
        assert_eq!(document, json!({"protocolVersion": 0}));
    }
}
