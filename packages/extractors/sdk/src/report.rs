//! What an extractor reports besides its extraction: warnings that don't fail it, and, when it fails, why, in a form the
//! runner reads rather than guesses from stderr (docs/contracts/extractors.md#failures-and-warnings).
//!
//! A failed extractor writes one failure report to stdout and exits nonzero:
//! `{"protocolVersion": 0, "failure": {"summary": "…", "first": {"message": "…", "path": "src/a.ts", "line": 3}}}`.
//! Warnings travel as the extraction's (or the failure report's) `warnings`, each a [`Diagnostic`]; the runner takes
//! them off before it reads the extraction. Everything here reads leniently: a report the runner can't read is ignored,
//! never a reason to fail harder.

use projections_engine::messages::Message;
use serde_json::{Map, Value, json};
use std::sync::Mutex;

mod structured;
mod tool_text;

pub use structured::StructuredMessage;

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
///
/// A summary in the SDK's own words also has them as `words`, messages of the SDKs' catalog shown in order
/// (`[sdk.purpose-failed, sdk.tool-exited]`), whose English, joined with `: `, is the summary; a summary in anyone
/// else's words (an author's [`fail`], [`Summaries::Messages`]) has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub summary: String,
    pub first: Option<Diagnostic>,
    /// The summary as the SDKs' messages, in order, when it is in the SDK's own words; empty for any other summary.
    pub words: Vec<StructuredMessage>,
}

impl Failed {
    /// Its JSON, the failure report's `failure`.
    pub fn json(&self) -> Value {
        let mut value = json!({"summary": self.summary});
        if let Some(first) = &self.first {
            value["first"] = first.json();
        }
        if !self.words.is_empty() {
            value["words"] = structured::words_json(&self.words);
        }
        value
    }

    /// One read from a failure report's `failure`: `None` unless it has a nonempty `summary`. Words it can't read
    /// wholly are left out, the summary saying the failure as it would without them, and so are all of them when the
    /// summary is cut to its bound, as they'd no longer say it.
    pub fn from_json(value: &Value) -> Option<Self> {
        let summary = value["summary"].as_str().map(str::trim).filter(|text| !text.is_empty())?;
        Some(Self {
            summary: bounded(summary),
            first: Diagnostic::from_json(&value["first"]),
            words: fitting(summary, structured::words_in(&value["words"])),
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

impl Failed {
    /// What the failure says where others read it (a CI artifact, a pull request comment, a job summary): its summary,
    /// and its first error's location and code, never that error's message, which is a tool's own text and stays in
    /// the run's log: `The build of App.csproj failed with 2 errors. First: src/App.cs:12 CS0103`.
    pub fn envelope(&self) -> String {
        let Some(first) = &self.first else {
            return self.summary.clone();
        };
        let at = match (first.location(), &first.code) {
            (Some(location), Some(code)) => format!("{location} {code}"),
            (Some(location), None) => location,
            (None, Some(code)) => code.clone(),
            (None, None) => return self.summary.clone(),
        };
        let stop = if self.summary.ends_with(['.', '!', '?', ':']) { "" } else { "." };
        format!("{}{stop} First: {at}", self.summary)
    }

    /// The failure `error` reports, sharing its messages ([`Summaries::Messages`]): the [`Failed`] in its chain, else
    /// one whose summary is the chain's own messages, where a tool that failed ([`crate::Failure`]) says only that it
    /// failed, not what it wrote, which stays on stderr.
    /// Any other message in an error that holds one could repeat what the tool was given or wrote, so that error says
    /// only the tool's program and how it ended. A message that repeats the next's after `: ` says only its own words.
    /// The `purpose` a failed tool's runner was given leads it ([`Failed::summarized`]).
    pub fn of(error: &anyhow::Error) -> Self {
        Self::summarized(error, Summaries::Messages)
    }

    /// [`Summaries::Messages`], without the purpose that leads it.
    fn in_messages(error: &anyhow::Error) -> Self {
        if let Some(failed) = failed_in(error) {
            return failed;
        }
        // The purpose is said once, where it leads.
        let purpose = error.downcast_ref::<Purposed>().map(ToString::to_string);
        // A failed tool's whole message, which ends with what it wrote: no other message may share it.
        let wrote: Option<String> = error
            .chain()
            .find_map(|cause| cause.downcast_ref::<crate::Failure>())
            .map(|failure| failure.to_string().trim().to_owned());
        let causes: Vec<_> = error.chain().collect();
        let mut parts: Vec<String> = vec![];
        for (index, cause) in causes.iter().enumerate() {
            let part = match cause.downcast_ref::<crate::Failure>() {
                Some(failure) => failure.message.clone(),
                // Behind a failed tool, a message is its own words alone; any other chain is said as it is.
                None if wrote.is_none() => cause.to_string(),
                None => tool_text::without(
                    &tool_text::own_words(cause.to_string(), causes.get(index + 1).map(ToString::to_string)),
                    wrote.as_deref().unwrap_or_default(),
                ),
            };
            if !part.is_empty() && !parts.contains(&part) && purpose.as_ref() != Some(&part) {
                parts.push(part);
            }
            if cause.is::<crate::Failure>() {
                break;
            }
        }
        let summary = parts.join(": ");
        Self {
            summary: bounded(if summary.trim().is_empty() {
                crate::contract::messages::EXTRACTOR_FAILED
            } else {
                summary.trim()
            }),
            first: None,
            words: Vec::new(),
        }
    }
}

/// What a failure report's summary shares of an error the extractor didn't report with [`fail`]
/// (.decisions/0034-failure-summaries-are-the-sdks-words.md). Either way the whole error goes to stderr, the run's log,
/// which the runner's summary points to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Summaries {
    /// Only the SDK's own words: which tool its runner ran failed and how, else that the extractor failed. Report a
    /// reason you want shared with [`fail`].
    #[default]
    Sdk,
    /// The error chain's messages, outermost first ([`Failed::of`]), with a tool's output from the SDK's runner still
    /// left out. Choosing it designates your errors' messages for output, shared beyond the run's log (a pull request
    /// comment, a CI artifact): you are responsible for none of them holding a tool's output or a secret.
    Messages,
}

impl Failed {
    /// The failure `error` reports, its summary as `summaries` says: the [`Failed`] in its chain whichever it is. Either
    /// way, the `purpose` a failed tool's runner was given ([`crate::ToolCommand::purpose`]) leads it, once:
    /// `Reading the packages failed: npm exited with exit code 1`.
    pub fn summarized(error: &anyhow::Error, summaries: Summaries) -> Self {
        let mut failed = match summaries {
            Summaries::Messages => Self::in_messages(error),
            Summaries::Sdk => Self::in_sdk_words(error),
        };
        if let Some(purpose) = error.downcast_ref::<Purposed>() {
            let led = format!("{purpose}: {}", failed.summary);
            failed.words = fitting(&led, structured::led_by(&purpose.message(), failed.words));
            failed.summary = bounded(&led);
        }
        failed
    }

    /// [`Summaries::Sdk`]: the [`Failed`] in `error`'s chain, else the SDK's words for a tool its runner ran
    /// ([`crate::Failure`] and the like), else the shared words. No other message is shared.
    fn in_sdk_words(error: &anyhow::Error) -> Self {
        if let Some(failed) = failed_in(error) {
            return failed;
        }
        let (summary, words) = error.chain().find_map(crate::process::tool_said).unwrap_or_else(|| {
            let failed = Message::new(crate::words::EXTRACTOR_FAILED);
            (crate::words::english(&failed), vec![StructuredMessage::from(&failed)])
        });
        Self {
            words: fitting(&summary, words),
            summary: bounded(&summary),
            first: None,
        }
    }
}

/// The [`Failed`] in `error`'s chain, if any.
fn failed_in(error: &anyhow::Error) -> Option<Failed> {
    // A failure added as context is found by the error, not by its chain.
    error
        .downcast_ref::<Failed>()
        .or_else(|| error.chain().find_map(|cause| cause.downcast_ref::<Failed>()))
        .cloned()
}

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
        words: Vec::new(),
    }
    .into()
}

/// A failure report: `failure`, and the `warnings` reported before it.
pub fn failure_report(failure: &Failed, warnings: &[Diagnostic]) -> Value {
    let mut report = json!({"protocolVersion": crate::PROTOCOL_VERSION, "failure": failure.json()});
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
    if value["protocolVersion"] != crate::PROTOCOL_VERSION {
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
/// protocol, as the Node helper does): its [`Failed`], with its warnings reported to `cx` and all its stderr, as the
/// runner kept it, in the diagnostics ([`crate::Context::diagnose_whole`]), since that is the whole error its failure
/// points to. Any other error as it is.
pub(crate) fn reported_by_tool(cx: &crate::Context, error: anyhow::Error) -> anyhow::Error {
    let Some(failure) = error.downcast_ref::<crate::Failure>() else {
        return error;
    };
    let Some((failed, warnings)) = read_failure_report(&failure.stdout) else {
        return error;
    };
    cx.diagnose_whole(&String::from_utf8_lossy(&failure.stderr));
    for warning in warnings {
        cx.warn(warning);
    }
    failed.into()
}

/// What the extractor was doing when a tool its runner ran failed, in its author's words: context on the tool's error,
/// which stays its root (and so still downcasts to [`crate::Failure`] and the like), said as `{purpose} failed`.
#[derive(Debug)]
struct Purposed(String);

impl Purposed {
    /// What it says, as the SDKs' message.
    fn message(&self) -> Message {
        Message::new(crate::words::PURPOSE_FAILED).arg("purpose", self.0.as_str())
    }
}

impl std::fmt::Display for Purposed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&crate::words::english(&self.message()))
    }
}

/// `error` with `purpose` as its context ([`Purposed`]), on one line with its whitespace runs made single spaces; as it
/// is when the purpose is missing, blank or only whitespace.
pub(crate) fn purposed(purpose: Option<&str>, error: anyhow::Error) -> anyhow::Error {
    let purpose = purpose.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    if purpose.is_empty() {
        return error;
    }
    error.context(Purposed(purpose))
}

/// `text` without credentials ([`crate::redaction::without_credentials`]), then cut to [`MAX_TEXT_CHARS`] characters
/// with an ellipsis: removed from the whole of it first, since a cut can keep a URL's password and drop the `@host`
/// that marks it as one.
fn bounded(text: &str) -> String {
    let text = crate::redaction::without_credentials(text);
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.into_owned(),
    }
}

/// The words of a summary whose whole text is `text`: none when [`bounded`] cuts it, as they'd no longer say it.
fn fitting(text: &str, words: Vec<StructuredMessage>) -> Vec<StructuredMessage> {
    if crate::redaction::without_credentials(text).chars().count() > MAX_TEXT_CHARS {
        Vec::new()
    } else {
        words
    }
}

pub use crate::contract::MAX_WARNINGS;
/// The most characters a summary, message, path or code keeps: a reason is one line someone reads.
const MAX_TEXT_CHARS: usize = 1000;
/// The most bytes a failure report may take on stdout.
const MAX_REPORT_BYTES: usize = 256 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_default_a_summary_is_only_the_sdks_words() {
        let error = anyhow::anyhow!("the file is empty").context("Cannot read s3cr3t.yaml");
        assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "The extractor failed");
        assert_eq!(
            Failed::summarized(&error, Summaries::Messages).summary,
            "Cannot read s3cr3t.yaml: the file is empty"
        );
        let said = fail("Nothing to read", None).context("Cannot read s3cr3t.yaml");
        assert_eq!(Failed::summarized(&said, Summaries::Sdk).summary, "Nothing to read");
    }

    #[test]
    fn a_tool_that_never_started_says_only_which() {
        let argv = ["/nonexistent/tool".to_owned()];
        let missing = crate::spawn_bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 10).unwrap_err();
        let error = missing.context("Token s3cr3t-wrapper failed");
        assert_eq!(
            Failed::summarized(&error, Summaries::Sdk).summary,
            "Could not start /nonexistent/tool"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_summary_cut_to_its_bound_has_no_words_which_would_say_more() {
        let exited = ["/bin/sh", "-c", "exit 3"].map(str::to_owned);
        let failure = || crate::spawn_bounded(&exited, std::path::Path::new("/"), None, &Default::default(), 10).unwrap_err();
        let short = Failed::summarized(&purposed(Some("Building"), failure()), Summaries::Sdk);
        assert_eq!(short.words.len(), 2, "{short:?}");
        let long = Failed::summarized(&purposed(Some(&"Building ".repeat(120)), failure()), Summaries::Sdk);
        assert!(long.summary.ends_with('…'), "{}", long.summary);
        assert!(long.words.is_empty(), "{:?}", long.words);
        let tool = format!("/{}", "t".repeat(1100));
        let missing = crate::spawn_bounded(&[tool], std::path::Path::new("/"), None, &Default::default(), 10).unwrap_err();
        let unstarted = Failed::summarized(&missing, Summaries::Sdk);
        assert!(unstarted.summary.ends_with('…'), "{}", unstarted.summary);
        assert!(unstarted.words.is_empty(), "{:?}", unstarted.words);
    }

    #[cfg(unix)]
    #[test]
    fn a_purpose_leads_either_summary_once_and_the_tool_s_error_stays_its_root() {
        let argv = ["/nonexistent/tool".to_owned()];
        let missing = crate::spawn_bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 10).unwrap_err();
        let purposed_twice = purposed(Some(" Reading\tthe\n packages "), purposed(Some("Reading the packages"), missing));
        let error = crate::tool_failure("/nonexistent/tool", purposed_twice);
        assert!(error.downcast_ref::<crate::process::NotStarted>().is_some(), "{error:#}");
        assert_eq!(
            Failed::summarized(&error, Summaries::Sdk).summary,
            "Reading the packages failed: Could not start /nonexistent/tool"
        );
        let shared = Failed::of(&error).summary;
        assert!(
            shared.starts_with("Reading the packages failed: Extractor tool /nonexistent/tool failed"),
            "{shared}"
        );
        assert_eq!(shared.matches("Reading the packages").count(), 1, "{shared}");
        let exited = ["/bin/sh", "-c", "exit 3"].map(str::to_owned);
        let failure = crate::spawn_bounded(&exited, std::path::Path::new("/"), None, &Default::default(), 10).unwrap_err();
        let error = purposed(Some("Building the application"), failure);
        assert!(error.downcast_ref::<crate::Failure>().is_some());
        assert_eq!(
            Failed::summarized(&error, Summaries::Sdk).summary,
            "Building the application failed: /bin/sh exited with exit code 3"
        );
        let wordy = ["/bin/sh", "-c", "echo too much"].map(str::to_owned);
        let over = crate::spawn_bounded(&wordy, std::path::Path::new("/"), None, &Default::default(), 1).unwrap_err();
        assert!(purposed(Some("Listing"), over).downcast_ref::<crate::TooMuchOutput>().is_some());
    }

    #[test]
    fn a_failure_a_purposed_tool_reported_is_led_by_its_purpose() {
        let error = purposed(
            Some("Reading the helper's answer"),
            fail("The helper failed", Some(Diagnostic::new("why"))),
        );
        let failed = Failed::summarized(&error, Summaries::Sdk);
        assert_eq!(failed.summary, "Reading the helper's answer failed: The helper failed");
        assert_eq!(failed.first, Some(Diagnostic::new("why")));
    }

    #[test]
    fn a_blank_purpose_is_none() {
        for blank in [None, Some(""), Some(" \n\t ")] {
            let error = purposed(blank, anyhow::anyhow!("Cannot read the schema"));
            assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "The extractor failed");
            assert_eq!(Failed::of(&error).summary, "Cannot read the schema");
        }
    }

    #[test]
    fn a_failure_reads_as_its_summary_then_its_first_located_error() {
        let first = Diagnostic::new("Object literal may only specify known properties")
            .at("src/plugins/build.ts", Some(924))
            .code("TS2353");
        let failed = Failed {
            summary: "TypeScript reported 12 errors in the sources it reads".into(),
            first: Some(first),
            words: Vec::new(),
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
    fn the_envelope_keeps_the_summary_location_and_code_and_leaves_the_tool_s_message() {
        let failed = Failed {
            summary: "The build of App.csproj failed with 2 errors".into(),
            first: Some(Diagnostic::new("pj-canary-message").at("src/App.cs", Some(12)).code("CS0103")),
            words: Vec::new(),
        };
        assert_eq!(
            failed.envelope(),
            "The build of App.csproj failed with 2 errors. First: src/App.cs:12 CS0103"
        );
        let unlocated = Failed {
            summary: "It failed.".into(),
            first: Some(Diagnostic::new("pj-canary-message")),
            words: Vec::new(),
        };
        assert_eq!(unlocated.envelope(), "It failed.");
    }

    #[test]
    fn a_failed_tool_s_output_is_no_part_of_the_failure_an_error_reports() {
        let tool = crate::Failure {
            message: "dotnet exited with exit code 1".into(),
            stdout: b"pj-canary-stdout".to_vec(),
            stderr: b"Unhandled exception: pj-canary-stderr".to_vec(),
            words: Vec::new(),
        };
        let error = anyhow::Error::new(tool).context("Extractor tool dotnet failed");
        assert!(format!("{error:#}").contains("pj-canary-stderr"), "the run's log keeps it");
        // Sharing its messages, the error says the context's words and the tool's, never what the tool wrote.
        let failed = Failed::of(&error);
        assert_eq!(failed.summary, "Extractor tool dotnet failed: dotnet exited with exit code 1");
        assert!(!failed.to_string().contains("pj-canary"), "{failed}");
        // In the SDK's words, only the tool's.
        assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "dotnet exited with exit code 1");
        // A failure the extractor reported is reported as it is, the context around it aside.
        let reported = fail("It failed", Some(Diagnostic::new("why"))).context("outer");
        assert_eq!(Failed::of(&reported).to_string(), "It failed. First: why");
        let added = anyhow::anyhow!("pj-canary-inner").context(Failed {
            summary: "It failed".into(),
            first: None,
            words: Vec::new(),
        });
        assert_eq!(Failed::of(&added).to_string(), "It failed");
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
    fn a_field_s_credentials_are_removed_before_it_is_cut() {
        // Cut first, the field would keep the start of the password and lose the `@host` that marks it as one.
        let text = format!("{} https://user:pj-canary-password@example.test/x", "x".repeat(MAX_TEXT_CHARS - 24));
        let report = json!({"protocolVersion": 0, "failure": {"summary": text, "first": {"message": text}}});
        let (failed, _) = read_failure_report(report.to_string().as_bytes()).expect("a report");
        for field in [&failed.summary, &failed.first.as_ref().expect("a first error").message] {
            assert!(!field.contains("pj-canary") && !field.contains("user:"), "{field}");
        }
        let error = anyhow::anyhow!(text);
        assert!(!Failed::of(&error).summary.contains("pj-canary"));
    }

    #[test]
    fn a_read_summary_cut_to_its_bound_drops_its_words() {
        let words = json!([{"id": "sdk.tool-failed", "args": {"tool": "t"}}]);
        let read = |summary: String| {
            let report = json!({"protocolVersion": 0, "failure": {"summary": summary, "words": words}});
            read_failure_report(report.to_string().as_bytes()).expect("a report").0
        };
        assert_eq!(read("Extractor tool t failed".to_owned()).words.len(), 1);
        let long = read(format!("Extractor tool {} failed", "t".repeat(MAX_TEXT_CHARS)));
        assert!(long.summary.ends_with('…'), "{}", long.summary);
        assert!(long.words.is_empty(), "{:?}", long.words);
    }

    #[test]
    fn warnings_come_off_an_extraction() {
        let mut document = json!({"protocolVersion": 0, "warnings": [{"message": "a", "path": "x.ts", "line": 2}, {"message": ""}]});
        let warnings = take_warnings(document.as_object_mut().expect("an object"));
        assert_eq!(warnings, vec![Diagnostic::new("a").at("x.ts", Some(2))]);
        assert_eq!(document, json!({"protocolVersion": 0}));
    }
}
