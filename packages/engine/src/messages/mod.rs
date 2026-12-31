//! Structured messages and their English (decisions 0099 and 0119): a producer of words a viewer reads keeps them in a
//! MessageFormat 2 catalog beside its code, `messages/en.json`, which it embeds, and emits each message as its ID and
//! arguments (`Message`) with its English formatted from that catalog here. Hosts word the same message in the
//! viewer's language from catalogs; Rust only ever formats English.
//!
//! The subset of MessageFormat 2 formatted here is what producers' catalogs use: text with its escapes (`\\`, `\{`,
//! `\|`, `\}`); `{$name}` and `{$name :string}` for a string; `{$count :integer}` for a whole number, with English's
//! thousands separators unless `useGrouping=never`; `{$size :kit:bytes}` for a byte count (options of both in
//! [`number`]); `{$items :kit:list}` for a list of strings (its options in [`list`]); `{#code}…{/code}`
//! markup, said as a prose code span; and `.input {$name :string}` and `.input {$count :integer}` declarations with
//! a `.match` on them, whose variants have literal keys and `*`: a count's key is a whole number, matched exactly, or
//! its English plural category (`one` for 1, else `other`). Anything else is refused when the catalog is read, and a missing argument when
//! a message is formatted. A catalog's JSON is read, and a message written as JSON, at the Engine's boundary
//! (`crate::message_catalog`, `crate::message_json`).

mod cursor;
mod format;
mod list;
mod number;
mod pattern;
mod syntax;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use syntax::Source;

/// A message argument: data shown as written. Text (a name, a path, a value as written), a whole number (a count),
/// or a list of text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Text(String),
    Integer(i64),
    List(Vec<String>),
}

impl From<&str> for Arg {
    fn from(text: &str) -> Arg {
        Arg::Text(text.to_owned())
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Arg {
        Arg::Text(text)
    }
}

impl From<i64> for Arg {
    fn from(number: i64) -> Arg {
        Arg::Integer(number)
    }
}

impl From<usize> for Arg {
    fn from(count: usize) -> Arg {
        Arg::Integer(i64::try_from(count).unwrap_or(i64::MAX))
    }
}

impl<T: Into<String>> From<Vec<T>> for Arg {
    fn from(items: Vec<T>) -> Arg {
        Arg::List(items.into_iter().map(Into::into).collect())
    }
}

/// A message as a producer emits it: its ID in its producer's catalog (`rules.cycle`) and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: &'static str,
    pub args: BTreeMap<String, Arg>,
}

impl Message {
    pub fn new(id: &'static str) -> Message {
        Message { id, args: BTreeMap::new() }
    }

    /// The message with the argument `name` set to `value`.
    pub fn arg(mut self, name: &str, value: impl Into<Arg>) -> Message {
        self.args.insert(name.to_owned(), value.into());
        self
    }
}

/// One producer's English messages: MessageFormat 2 sources by ID, as its catalog file holds them (read from JSON at
/// the boundary, `crate::message_catalog`).
#[derive(Clone, Debug)]
pub struct Catalog {
    messages: BTreeMap<String, Source>,
}

impl Catalog {
    /// Reads each message, refusing one outside the subset this module formats.
    pub fn new(sources: impl IntoIterator<Item = (String, String)>) -> Result<Catalog, String> {
        let mut messages = BTreeMap::new();
        for (id, source) in sources {
            let parsed = syntax::parse(&source).map_err(|error| format!("The message `{id}` doesn't parse: {error}"))?;
            messages.insert(id, parsed);
        }
        Ok(Catalog { messages })
    }

    /// Every message's ID, sorted.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.messages.keys().map(String::as_str)
    }

    /// `message` in English.
    pub fn format(&self, message: &Message) -> Result<String, String> {
        let source = self
            .messages
            .get(message.id)
            .ok_or_else(|| format!("The catalog has no message `{}`", message.id))?;
        format::format(source, &message.args).map_err(|error| format!("The message `{}`: {error}", message.id))
    }
}
