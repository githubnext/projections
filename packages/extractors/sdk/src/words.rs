//! The SDKs' own words for a failure (decisions 0216 and 0222): each message's ID in the extractor SDKs' English
//! catalog, `messages/en.json`, whose IDs and arguments every SDK emits alike, and its English, formatted from that
//! catalog, so a failure's summary and its words can't drift.

use projections_engine::message_catalog;
use projections_engine::messages::{Catalog, Message};
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

/// The extractor SDKs' English catalog: MessageFormat 2 sources by message ID.
pub(crate) const CATALOG: &str = include_str!("../messages/en.json");

/// An extractor that ended with an error the SDK has no other words for.
pub(crate) const EXTRACTOR_FAILED: &str = "sdk.extractor-failed";
/// What the extractor was doing when a tool its runner ran failed, in its author's words (`purpose`).
pub(crate) const PURPOSE_FAILED: &str = "sdk.purpose-failed";
/// A tool its runner couldn't start.
pub(crate) const TOOL_NOT_STARTED: &str = "sdk.tool-not-started";
/// A tool that exited with an exit code other than 0.
pub(crate) const TOOL_EXITED: &str = "sdk.tool-exited";
/// A tool a signal stopped: `by` says whether by its name (`name`) or only its number (`number`).
#[cfg(any(unix, test))]
pub(crate) const TOOL_STOPPED: &str = "sdk.tool-stopped";
/// A tool that ended otherwise, as the platform says its status.
pub(crate) const TOOL_ENDED: &str = "sdk.tool-ended";
/// A tool whose stdout isn't UTF-8.
pub(crate) const TOOL_STDOUT_NOT_UTF8: &str = "sdk.tool-stdout-not-utf8";
/// A tool that wrote more to stdout than it was allowed: `over` says which limit, and which setting raises it.
pub(crate) const TOOL_OUTPUT_TOO_LARGE: &str = "sdk.tool-output-too-large";

/// Every ID this SDK emits. The catalog holds a few more, which only other SDKs emit (a stage's failure, a command the
/// language's own process API ran, a tool's failure as another SDK words it).
#[cfg(test)]
const IDS: [&str; 8] = [
    EXTRACTOR_FAILED,
    PURPOSE_FAILED,
    TOOL_NOT_STARTED,
    TOOL_EXITED,
    TOOL_STOPPED,
    TOOL_ENDED,
    TOOL_STDOUT_NOT_UTF8,
    TOOL_OUTPUT_TOO_LARGE,
];

/// The catalog, read once. It is embedded, and its tests format every message, so it always reads.
fn catalog() -> &'static Catalog {
    static PARSED: OnceLock<Catalog> = OnceLock::new();
    PARSED.get_or_init(|| message_catalog(CATALOG).expect("the SDK's catalog parses"))
}

/// `message`, one of the SDK's own, in English. Its tests format each with every argument it is given.
pub(crate) fn english(message: &Message) -> String {
    catalog().format(message).expect("the SDK's catalog formats its own messages")
}
