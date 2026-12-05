//! Why a swept extraction failed, in the extractor's own words, and what it said around that.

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
/// runner's reason when it says more than how the extractor exited (the extractor's own report comes first); else the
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
    let runner = cell["error"].as_str();
    runner
        .filter(|error| !only_exit(error))
        .or(lines.last().copied())
        .or(runner)
        .unwrap_or("it failed")
        .to_owned()
}

/// An error line: `error: …`, a compiler's or MSBuild's `error CS0246: …` (after a location, as in
/// `App.csproj : error NETSDK1147: …`), `Error: …`, `System.IO.IOException: …`, `error[E0425]: …` or `fatal: …`.
fn error_line(line: &str) -> bool {
    static ERROR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?:^|[\s:)])error(?:\s+[A-Z]+[0-9]+)?\s?:|^error\[|^(?:Uncaught\s+)?[\w.$]*(?:Error|Exception):|^fatal:")
            .expect("a valid pattern")
    });
    ERROR.is_match(line)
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
