//! What a failed `dotnet build`, `restore` or `publish` said, errors first.
//!
//! MSBuild writes errors and warnings as they happen and a large project's
//! analyzers can write thousands of warnings after its first error, so the end
//! of its output, which a failure otherwise keeps, can hold only warnings.

use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure};
use std::collections::HashSet;

/// Bytes of the rewritten output at most: inside the 3 KiB a failure shows, so
/// it is shown whole rather than cut to its end.
const BUDGET: usize = 2800;
/// Of [`BUDGET`], the bytes the error lines may take; the tail gets the rest.
const ERRORS: usize = 2000;
/// Bytes kept of one very long line.
const LINE: usize = 600;
/// The stderr line that precedes the helper's stack trace (`Constants.TraceMarker` in `helper/`).
const TRACE_MARKER: &str = "Projections.Dotnet trace:";
/// The stderr line that precedes the helper's failure summary, the last thing
/// it writes (`Constants.FailureMarker` in `helper/`).
const FAILURE_MARKER: &str = "Projections.Dotnet failure:";
/// Where a cut of the helper's output says the whole of it is (`DotnetOutput.WholeError` in C#): the run's log, which
/// the CLI's failure names, outside CI the file it writes the run's whole error to.
const WHOLE_ERROR: &str = "the whole error is in the run's log";

/// Leads the output of the failed helper in `error`'s chain with the summary it
/// wrote of its exception ([`summary_first`]), when it wrote one, and reports the
/// failure by the exception's type. Its message quotes the application, which can
/// hold what it read from its configuration, so it is the failure's first error:
/// the run's log shows it, shared diagnostics leave it out. When the summary leaves
/// lines out, all the helper wrote goes to the run's log, whole
/// ([`Context::diagnose_whole`]), so the whole error is where the summary says.
pub(crate) fn helper_summary_first(cx: &Context, mut error: anyhow::Error) -> anyhow::Error {
    let Some(failure) = error.downcast_mut::<Failure>() else {
        return error;
    };
    let stderr = String::from_utf8_lossy(&failure.stderr).into_owned();
    let Some((shown, omitted)) = summarized(&stderr) else {
        return error;
    };
    if omitted > 0 {
        cx.diagnose_whole(&stderr);
    }
    let first = shown.lines().next().unwrap_or_default().to_owned();
    failure.stderr = shown.into_bytes();
    let failed = Failed {
        summary: helper_failed(&first),
        first: Some(Diagnostic::new(first)),
    };
    error.context(failed)
}

/// What a helper that failed with an exception whose summary's first line is `first` reports: the exception's type,
/// never its message.
fn helper_failed(first: &str) -> String {
    let exception = first
        .split_once(": ")
        .map(|(kind, _)| kind)
        .filter(|kind| !kind.is_empty() && kind.chars().all(|c| c.is_alphanumeric() || "._`+".contains(c)));
    match exception {
        Some(kind) => format!("The .NET helper failed with {kind}"),
        None => "The .NET helper failed".to_owned(),
    }
}

/// The helper's failure summary (each exception's type and message, and the
/// assembly and version a failed load requested), then as much of the stack
/// trace before it as fits, then how many lines were left out, including what
/// the application wrote before the trace, and that the whole error is in the
/// run's log ([`WHOLE_ERROR`]); `None` when `stderr` has no summary. The helper writes the summary
/// last, so it survives a failure keeping only the end of a long output; a trace
/// long enough to cut its own marker from that end leaves only trace before the
/// summary.
#[cfg(test)]
pub(crate) fn summary_first(stderr: &str) -> Option<String> {
    summarized(stderr).map(|(text, _)| text)
}

/// [`summary_first`], and how many lines it left out.
fn summarized(stderr: &str) -> Option<(String, usize)> {
    // Each marker is a line of its own: one quoted inside a message is the message's.
    let stderr = format!("\n{}", stderr.replace("\r\n", "\n"));
    let (before, summary) = stderr.rsplit_once(&format!("\n{FAILURE_MARKER}\n"))?;
    let (application, trace) = before.rsplit_once(&format!("\n{TRACE_MARKER}\n")).unwrap_or(("", before));
    let mut text = String::new();
    let mut shown = 0;
    let lines = written(summary).chain(written(trace)).collect::<Vec<_>>();
    let summarized = written(summary).count();
    for (index, line) in lines.iter().enumerate() {
        let line = cut(without_credentials(line.trim_end()));
        // The summary is kept whole within the budget; the trace only while room is left for the count.
        let room = if index < summarized { BUDGET } else { BUDGET - 100 };
        if shown > 0 && text.len() + line.len() + 1 > room {
            break;
        }
        text.push_str(&line);
        text.push('\n');
        shown += 1;
    }
    let omitted = lines.len() - shown + written(application).count();
    if omitted > 0 {
        let plural = if omitted == 1 { "line" } else { "lines" };
        text.push_str(&format!("[{omitted} more {plural} of output omitted; {WHOLE_ERROR}]\n"));
    }
    Some((text, omitted))
}

/// The lines of `text` that aren't blank.
fn written(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| !line.trim().is_empty())
}

/// Everything a failed `dotnet` command in `error`'s chain said, its stdout then
/// its stderr, rather than the end of it its message keeps, which can start past
/// its first error: for telling why it failed. `error`'s message when the command
/// said nothing or none failed.
pub fn said_in_full(error: &anyhow::Error) -> String {
    match error.downcast_ref::<Failure>() {
        Some(failure) if !failure.stdout.is_empty() || !failure.stderr.is_empty() => format!(
            "{}\n{}",
            String::from_utf8_lossy(&failure.stdout),
            String::from_utf8_lossy(&failure.stderr)
        ),
        _ => format!("{error:#}"),
    }
}

/// Rewrites the output of the failed `dotnet` command in `error`'s chain to
/// [`errors_first`], when it reported any error lines.
pub fn abridged(mut error: anyhow::Error) -> anyhow::Error {
    if let Some(failure) = error.downcast_mut::<Failure>() {
        let output = format!(
            "{}\n{}",
            String::from_utf8_lossy(&failure.stdout),
            String::from_utf8_lossy(&failure.stderr)
        );
        if let Some(shown) = errors_first(&output) {
            failure.stdout = Vec::new();
            failure.stderr = shown.into_bytes();
        }
    }
    error
}

/// `output`'s distinct error lines (`error CS0103: …`, `error NETSDK1147: …`,
/// `error NU1301: …`, MSBuild's `error : …`) first, then how many errors,
/// warnings and other lines were left out, then its last lines; `None` when it
/// reported no error.
pub(crate) fn errors_first(output: &str) -> Option<String> {
    let mut seen = HashSet::new();
    // MSBuild repeats each error and warning in its summary.
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty() && seen.insert(line.trim()))
        .collect();
    let errors: Vec<usize> = (0..lines.len()).filter(|index| kind(lines[*index]) == Kind::Error).collect();
    if errors.is_empty() {
        return None;
    }
    let mut shown = HashSet::new();
    let mut head: Vec<String> = Vec::new();
    let mut used = 0;
    for index in &errors {
        let line = cut(without_credentials(lines[*index].trim()));
        if !head.is_empty() && used + line.len() + 1 > ERRORS {
            break;
        }
        used += line.len() + 1;
        head.push(line);
        shown.insert(*index);
    }
    let mut tail = Vec::new();
    for index in (0..lines.len()).rev() {
        if shown.contains(&index) {
            continue;
        }
        let line = cut(without_credentials(lines[index].trim()));
        if used + line.len() + 1 > BUDGET - 100 {
            break;
        }
        used += line.len() + 1;
        tail.push(line);
        shown.insert(index);
    }
    tail.reverse();
    let omitted = |wanted: Kind| {
        (0..lines.len())
            .filter(|index| !shown.contains(index) && kind(lines[*index]) == wanted)
            .count()
    };
    let counts: Vec<String> = [
        (omitted(Kind::Error), "more error", "more errors"),
        (omitted(Kind::Warning), "warning", "warnings"),
        (omitted(Kind::Other), "other line", "other lines"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
    .collect();
    let mut text = head.join("\n");
    text.push('\n');
    if let Some((last, rest)) = counts.split_last() {
        let counted = if rest.is_empty() {
            last.clone()
        } else {
            format!("{} and {last}", rest.join(", "))
        };
        text.push_str(&format!("[{counted} omitted]\n"));
    }
    for line in tail {
        text.push_str(&line);
        text.push('\n');
    }
    Some(text)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Error,
    Warning,
    Other,
}

/// Whether a line reports an error, a warning or neither, by the first marker it has.
pub(crate) fn kind(line: &str) -> Kind {
    match (marker(line, "error"), marker(line, "warning")) {
        (Some(error), Some(warning)) if warning < error => Kind::Warning,
        (Some(_), _) => Kind::Error,
        (None, Some(_)) => Kind::Warning,
        (None, None) => Kind::Other,
    }
}

/// Where `word` marks a diagnostic in `line`: at its start or after a `:`, then
/// an optional code (`CS0103`, `NU1301`, `MSB4018`, or an application's own, such as `MissingVersion` or `ERR_CONFIG`:
/// a capital, then letters, digits and underscores) and a `:`.
pub(crate) fn marker(line: &str, word: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = line[from..].find(word) {
        let at = from + found;
        from = at + word.len();
        let before = line[..at].trim_end();
        if !(before.is_empty() || before.ends_with(':')) {
            continue;
        }
        let rest = line[from..].trim_start();
        let length = rest
            .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .unwrap_or(rest.len());
        let code = &rest[..length];
        let coded = code.is_empty() || code.starts_with(|character: char| character.is_ascii_uppercase());
        if coded && rest[length..].trim_start().starts_with(':') {
            return Some(at);
        }
    }
    None
}

/// A line cut to [`LINE`] bytes, at a character boundary.
fn cut(mut line: String) -> String {
    if line.len() > LINE {
        let mut end = LINE;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.truncate(end);
    }
    line
}

/// `text` without the credentials of any URL in it (`https://user:token@host/…`).
pub fn without_credentials(text: &str) -> String {
    let mut text = text.to_owned();
    let mut from = 0;
    while let Some(found) = text[from..].find("://") {
        let host = from + found + 3;
        let end = text[host..]
            .find(|character: char| character == '/' || character.is_whitespace())
            .map_or(text.len(), |end| host + end);
        if let Some(at) = text[host..end].rfind('@') {
            text.replace_range(host..host + at + 1, "");
        }
        from = host;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Kind, errors_first, helper_summary_first, kind, summary_first};
    use projections_extractor_sdk::{Context, Failed, Failure, testing};

    /// A context for a dotnet-public-api extraction.
    fn context() -> Context {
        let root = std::env::temp_dir();
        let request = testing::request(&root, serde_json::json!({"id": "api", "extractor": "dotnet-public-api"}), true);
        Context::new("dotnet-public-api", request).unwrap()
    }

    #[test]
    fn a_helper_s_exception_is_reported_by_its_type_and_its_message_stays_in_the_log() {
        let stderr = "app log\nProjections.Dotnet trace:\nSystem.InvalidOperationException: Login failed\nProjections.Dotnet failure:\nSystem.InvalidOperationException: Login failed: Password=pj-canary-dotnet;\n";
        let cx = context();
        let error = helper_summary_first(
            &cx,
            Failure {
                message: "dotnet exited with exit code 1".into(),
                stdout: vec![],
                stderr: stderr.as_bytes().to_vec(),
            }
            .into(),
        );
        let failed = Failed::of(&error);
        assert_eq!(failed.summary, "The .NET helper failed with System.InvalidOperationException");
        assert!(!failed.envelope().contains("pj-canary"), "{}", failed.envelope());
        assert!(format!("{error:#}").contains("pj-canary-dotnet"), "the run's log keeps it");
        // The application's line is left out, and all the helper wrote is in the run's log, where the cut says.
        assert!(
            format!("{error:#}").contains("[1 more line of output omitted; the whole error is in the run's log]"),
            "{error:#}"
        );
        assert!(
            cx.diagnostics().starts_with("app log\nProjections.Dotnet trace:\n"),
            "{}",
            cx.diagnostics()
        );
    }

    #[test]
    fn all_a_failed_helper_wrote_is_in_the_run_s_log_however_much_the_diagnostics_keep() {
        // Between the 32 KiB the diagnostics keep of their end and the 64 KiB the SDK keeps of a tool's stderr.
        let line = |index: usize| format!("info: the application wrote line {index:04} while starting {}\n", "x".repeat(40));
        let application: String = (0..500).map(line).collect();
        let stderr = format!(
            "{application}Projections.Dotnet trace:\nat Main\nProjections.Dotnet failure:\nSystem.InvalidOperationException: from https://user:pj-canary-helper@db.example.test/x\n"
        );
        assert!((32 * 1024..projections_extractor_sdk::MAX_STDERR).contains(&stderr.len()));
        let cx = context();
        let failure = Failure {
            message: "dotnet exited with exit code 1".into(),
            stdout: vec![],
            stderr: stderr.as_bytes().to_vec(),
        };
        let error = helper_summary_first(&cx, failure.into());
        assert!(format!("{error:#}").contains("more lines of output omitted; the whole error is in the run's log]"));
        let diagnostics = cx.diagnostics();
        for index in [0, 250, 499] {
            assert!(diagnostics.contains(&line(index)), "line {index} is in the run's log");
        }
        assert!(diagnostics.contains("from https://db.example.test/x") && !diagnostics.contains("pj-canary"));
    }

    #[test]
    fn what_is_cut_from_a_helper_s_output_says_where_the_whole_error_is() {
        let stderr =
            "app log\nProjections.Dotnet trace:\nat Main\nProjections.Dotnet failure:\nSystem.InvalidOperationException: it failed\n";
        let shown = summary_first(stderr).unwrap();
        assert_eq!(
            shown,
            "System.InvalidOperationException: it failed\nat Main\n[1 more line of output omitted; the whole error is in the run's log]\n"
        );
        // Nothing left out, nothing said of it, and nothing written again.
        let whole = "Projections.Dotnet failure:\nSystem.InvalidOperationException: it failed\n";
        assert_eq!(summary_first(whole).unwrap(), "System.InvalidOperationException: it failed\n");
        let cx = context();
        let failure = Failure {
            message: "dotnet exited with exit code 1".into(),
            stdout: vec![],
            stderr: whole.as_bytes().to_vec(),
        };
        let _ = helper_summary_first(&cx, failure.into());
        assert_eq!(cx.diagnostics(), "");
    }

    #[test]
    fn a_marker_quoted_in_a_message_is_the_messages() {
        let shown =
            summary_first("Projections.Dotnet failure:\nSystem.InvalidOperationException: it said Projections.Dotnet failure: inline\n")
                .unwrap();
        assert!(shown.starts_with("System.InvalidOperationException: it said"), "{shown}");
    }

    #[test]
    fn output_without_the_helpers_summary_is_left_as_it_is() {
        assert_eq!(
            summary_first("Unhandled exception. System.Exception: crashed before Main caught it"),
            None
        );
    }

    #[test]
    fn lines_are_errors_warnings_or_neither() {
        assert_eq!(
            kind("/r/A.cs(3,9): error CS0103: The name 'x' does not exist [/r/A.csproj]"),
            Kind::Error
        );
        assert_eq!(kind("/r/A.csproj : error NU1301: Unable to load the service index"), Kind::Error);
        assert_eq!(kind("/sdk/NuGet.targets(198,5): error : Could not find file 'x'."), Kind::Error);
        assert_eq!(kind("MSBUILD : error MSB1009: Project file does not exist."), Kind::Error);
        assert_eq!(
            kind("error NETSDK1147: To build this project, the following workloads must be installed"),
            Kind::Error
        );
        assert_eq!(
            kind("/r/A.cs(9,5): warning CA1822: Member 'Run' does not access instance data; an error: maybe"),
            Kind::Warning
        );
        assert_eq!(kind("Build FAILED."), Kind::Other);
        assert_eq!(kind("/r/errors/A.cs is fine"), Kind::Other);
    }

    #[test]
    fn credentials_are_left_out_before_a_long_line_is_cut() {
        let token = "t".repeat(700);
        let line = format!(
            "/r/A.csproj : error NU1301: Unable to load the service index for source https://build:{token}@feed.test/v3/index.json."
        );
        let shown = errors_first(&line).unwrap();
        assert!(!shown.contains("ttt") && !shown.contains("build:"), "{shown}");
        assert!(shown.contains("https://feed.test/v3/index.json."), "{shown}");
    }
}
