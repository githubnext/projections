//! A failure's words as reports carry them (decision 0119): each message `{"id": …, "args": {…}}`, an ID of an SDK's
//! catalog and its arguments, read leniently and bounded as every other field is.

use projections_engine::messages::{Arg, Message};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// One message of a failure's words: its ID in an extractor SDK's catalog (`sdk.tool-exited`) and its arguments, which
/// a viewer words in its language beside the summary's English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuredMessage {
    pub id: String,
    pub args: BTreeMap<String, Arg>,
}

impl StructuredMessage {
    /// Its JSON, as reports carry it.
    pub fn json(&self) -> Value {
        let args: Map<String, Value> = self.args.iter().map(|(name, arg)| (name.clone(), arg_json(arg))).collect();
        json!({"id": self.id, "args": args})
    }

    /// One read from a report's JSON: `None` unless its ID has a message ID's shape and its arguments are within
    /// [`MAX_ARGS`], each named in at most [`MAX_ARG_NAME_CHARS`] and a list of at most [`MAX_LIST_ITEMS`]. Its text is
    /// bounded as a summary's is.
    fn from_json(value: &Value) -> Option<Self> {
        let id = value["id"].as_str().filter(|id| message_id(id))?;
        let args = projections_engine::message_args(&value["args"]).ok()?;
        let named = |name: &String| !name.is_empty() && name.chars().count() <= MAX_ARG_NAME_CHARS;
        if args.len() > MAX_ARGS || !args.keys().all(named) {
            return None;
        }
        let args = args
            .into_iter()
            .map(|(name, arg)| Some((name, bounded_arg(arg)?)))
            .collect::<Option<_>>()?;
        Some(Self { id: id.to_owned(), args })
    }
}

impl From<&Message> for StructuredMessage {
    fn from(message: &Message) -> Self {
        let args = message
            .args
            .iter()
            .filter_map(|(name, arg)| Some((name.clone(), bounded_arg(arg.clone())?)))
            .collect();
        Self {
            id: message.id.to_owned(),
            args,
        }
    }
}

fn arg_json(arg: &Arg) -> Value {
    match arg {
        Arg::Text(text) => json!(text),
        Arg::Integer(number) => json!(number),
        Arg::List(items) => json!(items),
    }
}

/// `arg` with its text bounded as a summary's is ([`super::bounded`]); `None` for a list longer than
/// [`MAX_LIST_ITEMS`].
fn bounded_arg(arg: Arg) -> Option<Arg> {
    match arg {
        Arg::Text(text) => Some(Arg::Text(super::bounded(&text))),
        Arg::List(items) if items.len() <= MAX_LIST_ITEMS => Some(Arg::List(items.iter().map(|item| super::bounded(item)).collect())),
        Arg::List(_) => None,
        Arg::Integer(number) => Some(Arg::Integer(number)),
    }
}

/// Whether `id` has a message ID's shape: its producer, a dot and a kebab-case name (`sdk.tool-exited`), in lowercase
/// letters, digits and `-`, within [`MAX_ID_CHARS`].
fn message_id(id: &str) -> bool {
    let part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    id.len() <= MAX_ID_CHARS && id.starts_with(|c: char| c.is_ascii_lowercase()) && id.contains('.') && id.split('.').all(part)
}

/// A failure's `words` as a report carries them.
pub(super) fn words_json(words: &[StructuredMessage]) -> Value {
    words.iter().map(StructuredMessage::json).collect()
}

/// The `words` of a report's `failure`: every message, or none when any can't be read or there are more than
/// [`MAX_WORDS`]. They only word the summary, which stays: a part of them would say less than it does.
pub(super) fn words_in(value: &Value) -> Vec<StructuredMessage> {
    let Some(messages) = value.as_array().filter(|messages| messages.len() <= MAX_WORDS) else {
        return Vec::new();
    };
    messages
        .iter()
        .map(StructuredMessage::from_json)
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// `words` led by `first`, when there are any to lead and the whole stays within [`MAX_WORDS`]; else none, as a summary
/// partly in other words has none.
pub(super) fn led_by(first: &Message, words: Vec<StructuredMessage>) -> Vec<StructuredMessage> {
    if words.is_empty() || words.len() >= MAX_WORDS {
        return Vec::new();
    }
    std::iter::once(first.into()).chain(words).collect()
}

/// The most messages a failure's words have, as the schemas allow one `words` list (`maxWordsMessages`).
pub(crate) const MAX_WORDS: usize = 4;
/// The longest message ID, in bytes, as the schemas allow (`maxMessageIdLength`).
const MAX_ID_CHARS: usize = 128;
/// The most arguments one message takes, as the schemas allow (`maxMessageArguments`).
const MAX_ARGS: usize = 32;
/// The longest argument name, in characters, as the schemas allow (`maxMessageArgumentNameLength`).
const MAX_ARG_NAME_CHARS: usize = 64;
/// The most items a list argument keeps: a failure's words name a few things, never an extraction's items.
const MAX_LIST_ITEMS: usize = 32;
