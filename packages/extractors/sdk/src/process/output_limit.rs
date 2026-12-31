//! A tool's stdout over the limit it was held to, and what raises that limit.

use super::MAX_STDOUT;
use crate::words::{TOOL_OUTPUT_TOO_LARGE, english};
use projections_engine::messages::Message;

/// The setting of a command that bounds its stdout below the extraction's limit, as this SDK names it
/// ([`crate::ToolCommand::max_stdout`]).
const SETTING: &str = "max_stdout";

/// A tool that wrote more to stdout than the extraction may read, or than its command allowed
/// ([`crate::ToolCommand::max_stdout`]): not a missing or broken tool, so its error says which setting raises the limit.
#[derive(Debug)]
pub struct TooMuchOutput {
    /// The tool, as its argv names it.
    pub tool: String,
    /// The limit it was held to, in bytes.
    pub limit: usize,
    /// How much it wrote, or `None` when that was more than [`MAX_STDOUT`].
    pub written: Option<usize>,
    /// The extraction's limit (`execution.maxOutputBytes`) when the command's own, lower one
    /// ([`crate::ToolCommand::max_stdout`]) is `limit`; `None` when `limit` is the extraction's.
    pub extraction_limit: Option<usize>,
}

impl TooMuchOutput {
    /// What it says, as the SDKs' message: which limit it wrote past (`over`), and which setting raises it.
    pub(crate) fn message(&self) -> Message {
        let message = Message::new(TOOL_OUTPUT_TOO_LARGE)
            .arg("tool", self.tool.as_str())
            .arg("setting", SETTING)
            .arg("most", MAX_STDOUT.to_string())
            .arg("mostSize", size_text(MAX_STDOUT));
        let Some(written) = self.written else {
            return message.arg("over", "most");
        };
        let over = match self.extraction_limit {
            Some(extraction) if written <= extraction => "command",
            Some(_) => "command-and-extraction",
            None => "extraction",
        };
        // Byte counts are said as written, as `max_stdout` takes them.
        let message = message
            .arg("over", over)
            .arg("written", written.to_string())
            .arg("writtenSize", size_text(written))
            .arg("limit", self.limit.to_string())
            .arg("limitSize", size_text(self.limit));
        match self.extraction_limit {
            Some(extraction) => message
                .arg("extraction", extraction.to_string())
                .arg("extractionSize", size_text(extraction)),
            None => message,
        }
    }
}

impl std::fmt::Display for TooMuchOutput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&english(&self.message()))
    }
}

impl std::error::Error for TooMuchOutput {}

/// `bytes` for people: `64 MiB`, `1.5 MiB`, `812 KiB`, `96 bytes`.
fn size_text(bytes: usize) -> String {
    const MIB: usize = 1024 * 1024;
    match bytes {
        _ if bytes >= MIB && bytes.is_multiple_of(MIB) => format!("{} MiB", bytes / MIB),
        _ if bytes >= MIB => format!("{:.1} MiB", bytes as f64 / MIB as f64),
        _ if bytes >= 1024 => format!("{} KiB", bytes / 1024),
        _ => format!("{bytes} bytes"),
    }
}
