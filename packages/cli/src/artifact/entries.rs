//! Entries that say a list of texts in a producer's words (decisions 0093 and 0119): a saved extraction's
//! `provenance.limitationEntries` and a comparison's `noticeEntries`, each its English (`message`) and, where a producer
//! said it in its catalog's words, those words (`words`), checked as the schema bounds them.

use anyhow::{Context, Result, ensure};
use serde_json::{Map, Value};

use super::{fields, object, text};

/// The most messages one `words` list holds (`maxWordsMessages`).
const MAX_WORDS: usize = 4;
/// The longest message ID, in characters (`maxMessageIdLength`).
const MAX_ID_CHARS: usize = 128;
/// The most arguments one message takes (`maxMessageArguments`).
const MAX_ARGS: usize = 32;
/// The longest argument name, in characters (`maxMessageArgumentNameLength`).
const MAX_ARG_NAME_CHARS: usize = 64;
/// What JSON adds around each argument (its name's quotes, a colon, a comma) and each message (`{"id":`, `"args":{}`).
const WORDS_PUNCTUATION_BYTES: usize = 16;
/// The most bytes an entry's words take beyond their arguments' values: their IDs and argument names, with their JSON.
pub(crate) const WORDS_STRUCTURE_BYTES: usize =
    MAX_WORDS * (MAX_ID_CHARS + WORDS_PUNCTUATION_BYTES + MAX_ARGS * (MAX_ARG_NAME_CHARS + WORDS_PUNCTUATION_BYTES));

/// A saved extraction's limitation entries, each `{message, words?}`, as written.
pub(super) fn limitation_entries(value: &Value) -> Result<Value> {
    entries(value, "provenance.limitationEntries", |message, label| {
        text(message, label).map(drop)
    })?;
    Ok(value.clone())
}

/// A saved comparison's notice entries, each `{message, words?}` with `message` its notice's English (`notice`
/// checks it as a notice's string is), as written.
pub(super) fn notice_entries(value: &Value, notice: impl Fn(&Value, &str) -> Result<()>) -> Result<Vec<Value>> {
    entries(value, "noticeEntries", notice).map(<[Value]>::to_vec)
}

/// `value`'s entries, labelled `label`, each `{message, words?}`, with its `message` as `message` checks it.
fn entries<'a>(value: &'a Value, label: &str, message: impl Fn(&Value, &str) -> Result<()>) -> Result<&'a [Value]> {
    let entries = value.as_array().with_context(|| format!("{label} must be an array"))?;
    for (index, entry) in entries.iter().enumerate() {
        let label = format!("{label}[{index}]");
        fields(entry, &["message", "words"], &label)?;
        message(&entry["message"], &format!("{label}.message"))?;
        if let Some(words) = entry.get("words") {
            validate_words(words, &format!("{label}.words"))?;
        }
    }
    Ok(entries)
}

/// A producer's words: 1 to [`MAX_WORDS`] messages, each `{id, args}`.
fn validate_words(value: &Value, label: &str) -> Result<()> {
    let messages = value.as_array().with_context(|| format!("{label} must be an array"))?;
    ensure!((1..=MAX_WORDS).contains(&messages.len()), "{label} holds 1 to {MAX_WORDS} messages");
    for (index, message) in messages.iter().enumerate() {
        let label = format!("{label}[{index}]");
        fields(message, &["id", "args"], &label)?;
        let id = message["id"].as_str().unwrap_or_default();
        ensure!(
            message_id(id),
            "{label}.id must be a message ID: its producer, a dot and a kebab-case name, in at most {MAX_ID_CHARS} characters"
        );
        validate_args(object(&message["args"], &format!("{label}.args"))?, &label)?;
    }
    Ok(())
}

/// A message's arguments: at most [`MAX_ARGS`], each named in 1 to [`MAX_ARG_NAME_CHARS`] characters, and a scalar or a
/// list of at most the most items an extraction has.
fn validate_args(args: &Map<String, Value>, label: &str) -> Result<()> {
    ensure!(args.len() <= MAX_ARGS, "{label}.args holds at most {MAX_ARGS} arguments");
    for (name, value) in args {
        ensure!(
            (1..=MAX_ARG_NAME_CHARS).contains(&name.chars().count()),
            "{label}.args names each argument in 1 to {MAX_ARG_NAME_CHARS} characters"
        );
        let scalar = |value: &Value| !value.is_array() && !value.is_object();
        let fits = match value {
            Value::Array(items) => items.len() <= projections_engine::MAX_RELATIONSHIPS && items.iter().all(scalar),
            other => scalar(other),
        };
        ensure!(fits, "{label}.args.{name} must be a scalar or a list of them");
    }
    Ok(())
}

/// Whether `id` has a message ID's shape (`messageIdPattern`): a lowercase letter, then lowercase letters, digits and
/// `-`, then one or more `.`-led parts of them.
fn message_id(id: &str) -> bool {
    let part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let mut parts = id.split('.');
    let producer = parts.next().unwrap_or_default();
    id.chars().count() <= MAX_ID_CHARS
        && producer.starts_with(|c: char| c.is_ascii_lowercase())
        && part(producer)
        && id.contains('.')
        && parts.all(part)
}

#[cfg(test)]
mod tests {
    use super::{MAX_ARG_NAME_CHARS, MAX_ARGS, MAX_ID_CHARS, MAX_WORDS, limitation_entries, message_id};
    use serde_json::{Value, json};

    #[test]
    fn the_bounds_are_the_published_schema_s() {
        let extraction: Value = serde_json::from_str(include_str!("../../../schemas/schemas/extraction-document/v0.json")).unwrap();
        let comparison: Value = serde_json::from_str(include_str!("../../../schemas/schemas/comparison-document/v0.json")).unwrap();
        for words in [
            &extraction["$defs"]["limitationEntry"]["properties"]["words"],
            &comparison["$defs"]["noticeEntry"]["properties"]["words"],
        ] {
            let args = &words["items"]["properties"]["args"];
            let bounds = [
                (&words["maxItems"], MAX_WORDS),
                (&words["items"]["properties"]["id"]["maxLength"], MAX_ID_CHARS),
                (&args["maxProperties"], MAX_ARGS),
                (&args["propertyNames"]["maxLength"], MAX_ARG_NAME_CHARS),
                (
                    &args["additionalProperties"]["anyOf"][1]["maxItems"],
                    projections_engine::MAX_RELATIONSHIPS,
                ),
            ];
            for (published, bound) in bounds {
                assert_eq!(published.as_u64(), Some(bound as u64));
            }
        }
    }

    #[test]
    fn entries_hold_a_message_and_a_producer_s_words() {
        let entries = json!([
            {"message": "The extractor warned: a.sql: skipped"},
            {"message": "The extractor warned: b", "words": [{"id": "cli.extractor-warned", "args": {"warning": "b", "n": [1, "x", null]}}]},
        ]);
        assert_eq!(limitation_entries(&entries).unwrap(), entries);
        for invalid in [
            json!({"message": "x"}),
            json!([{"message": ""}]),
            json!([{"message": "x", "note": "y"}]),
            json!([{"message": "x", "words": []}]),
            json!([{"message": "x", "words": [{"id": "Cli.x", "args": {}}]}]),
            json!([{"message": "x", "words": [{"id": "cli.x", "args": {"a": {"b": 1}}}]}]),
            json!([{"message": "x", "words": [{"id": "cli.x"}]}]),
        ] {
            assert!(limitation_entries(&invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn a_message_id_is_a_producer_a_dot_and_a_kebab_case_name() {
        for id in ["cli.extractor-warned", "rules.never.direct", "a1.b"] {
            assert!(message_id(id), "{id}");
        }
        for id in ["cli", "1cli.x", "cli.", "cli..x", "cli.X", "-cli.x"] {
            assert!(!message_id(id), "{id}");
        }
    }
}
