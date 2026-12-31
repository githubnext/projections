//! The CLI's own words (decision 0119): its English catalog, `messages/en.json`, which Rust embeds and formats each
//! message's English from. A saved extraction's limitations ([`crate::limitation`]) and a comparison's notices
//! ([`crate::notice`]) are its messages.

use projections_engine::message_catalog;
use projections_engine::messages::{Catalog, Message};
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

/// The CLI's English catalog: MessageFormat 2 sources by message ID.
pub(crate) const CATALOG: &str = include_str!("../../messages/en.json");

/// The catalog, read once. It is embedded, and its tests format every message, so it always reads.
pub(crate) fn catalog() -> &'static Catalog {
    static PARSED: OnceLock<Catalog> = OnceLock::new();
    PARSED.get_or_init(|| message_catalog(CATALOG).expect("the CLI's catalog parses"))
}

/// `message`, one of the CLI's own, in English. Its tests format each with every argument it is given.
pub(crate) fn english(message: &Message) -> String {
    catalog().format(message).expect("the CLI's catalog formats its own messages")
}

/// `message` naming the first `at_most` of `items` as `name`, and how many more as `more`: a message names a few,
/// then counts the rest.
pub(crate) fn naming(message: Message, name: &str, items: &[String], at_most: usize) -> Message {
    let named: Vec<String> = items.iter().take(at_most).cloned().collect();
    message.arg(name, named).arg("more", items.len().saturating_sub(at_most))
}
