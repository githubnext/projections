//! Why a swept extraction failed, in the extractor's own words, and what it said around that.

use crate::runtime::{error_line, located_line};
use serde_json::Value;

/// Lines of what the extractor said shown under the summary line's `reason`, at most [`CONTEXT_LINES`]: the details
/// after it (an SDK's requested version after "A compatible .NET SDK was not found"), or, when it is the last thing
/// said, what led up to it.
pub(super) fn context<'a>(cell: &'a Value, reason: &str) -> Vec<&'a str> {
    let lines = said(cell);
    match lines.iter().position(|line| line.starts_with(reason)) {
        Some(at) if at + 1 < lines.len() => lines[at + 1..].iter().take(CONTEXT_LINES).copied().collect(),
        Some(at) => lines[at.saturating_sub(CONTEXT_LINES)..at].to_vec(),
        None => lines[lines.len().saturating_sub(CONTEXT_LINES)..].to_vec(),
    }
}

/// Why a swept extraction failed, chosen when it failed from all of its `stderr`: the extractor's own report of its
/// failure, with what the runner knows about the run; else, when it `exited` unsuccessfully, the line [`failure_reason`]
/// picks, with what the runner knows unless that is the runner's own reason (`error`), which says it already; else a
/// timeout, cancellation or output limit, `error` itself.
pub(super) fn chosen(failure: &anyhow::Error, exited: bool, error: &Value, stderr: &str) -> String {
    if let Some(reported) = crate::runtime::reported_failure(failure) {
        return reported;
    }
    if !exited {
        return error.as_str().unwrap_or_default().to_owned();
    }
    let reason = failure_reason(&serde_json::json!({"error": error, "stderr": stderr}));
    if *error == reason.as_str() {
        reason
    } else {
        crate::runtime::with_circumstances(failure, reason)
    }
}

/// Lines of a failed cell's stderr shown under its reason, at most.
const CONTEXT_LINES: usize = 4;

/// The whole, meaningful lines a failed cell's stderr keeps, trimmed: no blank lines, stack frames or bare links.
fn said(cell: &Value) -> Vec<&str> {
    let stderr = cell["stderr"].as_str().unwrap_or_default();
    // A kept tail (`…` and the end of stderr) starts partway through a line, which says nothing whole.
    let whole = match stderr.strip_prefix('…') {
        Some(tail) => tail.split_once('\n').map_or("", |(_, rest)| rest),
        None => stderr,
    };
    whole
        .lines()
        .filter(|line| !stack_frame(line))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !link(line))
        .collect()
}

/// Why a swept cell failed, in the extractor's own words when it said any: its first error line (`error CS0246: …`,
/// `System.InvalidOperationException: …`, `… : error NU1101: …`), skipping one that only introduces the next; else the
/// first line naming a file and line with a message ([`located_line`]); else the runner's reason when it says more than how the extractor exited (the extractor's own report comes first); else the
/// last line it said. The first error is the cause; later lines are its consequences, advice or links. A cell's
/// `reason`, chosen this way from the whole stderr when it failed, wins over its kept end.
pub fn failure_reason(cell: &Value) -> String {
    // Chosen when the cell failed, from all of stderr rather than the end it keeps.
    if let Some(reason) = cell["reason"].as_str() {
        return reason.to_owned();
    }
    let lines = said(cell);
    let errors: Vec<&str> = lines.iter().copied().filter(|line| error_line(line)).collect();
    if let Some(error) = errors.iter().find(|line| !line.ends_with(':')).or(errors.first()) {
        return (*error).to_owned();
    }
    // A compiler's first located error (`src/a.ts:924: TS2353: …`) rather than the end of a nested explanation.
    if let Some(located) = lines.iter().find(|line| located_line(line)) {
        return (*located).to_owned();
    }
    let runner = cell["error"].as_str();
    runner
        .filter(|error| !only_exit(error))
        .or(lines.last().copied())
        .or(runner)
        .unwrap_or("it failed")
        .to_owned()
}

/// Whether the runner's reason only says how the extractor exited, not why.
fn only_exit(error: &str) -> bool {
    static EXIT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"exited with (?:exit )?(?:status|code):? -?[0-9]+\.?$").expect("a valid pattern"));
    EXIT.is_match(error.trim())
}

/// A line that is only a link (`https://aka.ms/dotnet/sdk-not-found`): where to read more, not what went wrong.
fn link(line: &str) -> bool {
    (line.starts_with("https://") || line.starts_with("http://")) && !line.contains(char::is_whitespace)
}

/// Whether a line is part of a .NET, Java or JavaScript stack trace (`   at Program.Main()`,
/// `   ... N more`, or `--- End of ...`) rather than an error message.
fn stack_frame(line: &str) -> bool {
    let trimmed = line.trim_start();
    (trimmed.len() < line.len() && (trimmed.starts_with("at ") || trimmed.starts_with("... "))) || trimmed.starts_with("--- End of ")
}
