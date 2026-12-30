//! Structured messages and their English (decisions 0099 and 0119): a producer of words a viewer reads keeps them in a
//! MessageFormat 2 catalog beside its code, `messages/en.json`, which it embeds, and emits each message as its ID and
//! arguments (`Message`) with its English formatted from that catalog here. Hosts word the same message in the
//! viewer's language from catalogs; Rust only ever formats English.
//!
//! The subset of MessageFormat 2 formatted here is what producers' catalogs use: text with its escapes (`\\`, `\{`,
//! `\|`, `\}`); `{$name}` and `{$name :string}` for a string; `{$count :integer}` for a whole number, with English's
//! thousands separators; `{$items :kit:list}` for a list of strings (its options in [`list`]); `{#code}…{/code}`
//! markup, said as a Markdown code span; and `.input {$name :string}` declarations with a `.match` on them, whose
//! variants have literal keys and `*`. Anything else is refused when the catalog is read, and a missing argument when
//! a message is formatted.

mod cursor;
mod format;
mod list;
mod pattern;
mod syntax;
#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use syntax::Source;

/// A message as a producer emits it: its ID in its producer's catalog (`rules.cycle`) and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: &'static str,
    pub args: Map<String, Value>,
}

impl Message {
    pub fn new(id: &'static str) -> Message {
        Message { id, args: Map::new() }
    }

    /// The message with the argument `name` set to `value`.
    pub fn arg(mut self, name: &str, value: impl Into<Value>) -> Message {
        self.args.insert(name.to_owned(), value.into());
        self
    }

    /// As documents carry it: `{"id": …, "args": {…}}`.
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "args": self.args})
    }
}

/// One producer's English messages, read from its catalog: a JSON object of MessageFormat 2 sources by ID.
#[derive(Clone, Debug)]
pub struct Catalog {
    messages: BTreeMap<String, Source>,
}

impl Catalog {
    /// Reads a catalog, refusing a message outside the subset this module formats.
    pub fn parse(json: &str) -> Result<Catalog, String> {
        let object: Map<String, Value> = serde_json::from_str(json).map_err(|error| format!("The catalog isn't a JSON object: {error}"))?;
        let mut messages = BTreeMap::new();
        for (id, source) in object {
            let source = source.as_str().ok_or_else(|| format!("The message `{id}` isn't a string"))?;
            let parsed = syntax::parse(source).map_err(|error| format!("The message `{id}` doesn't parse: {error}"))?;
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
