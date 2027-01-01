//! Producers' message catalogs and structured messages as JSON (decision 0222): a catalog file read into the typed
//! [`Catalog`], and a [`Message`] written as documents carry it (`{"id": …, "args": {…}}`) or its arguments read back.

use crate::messages::{Arg, Catalog, Message};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A producer's catalog from its file: a JSON object of MessageFormat 2 sources by message ID.
pub fn message_catalog(json: &str) -> Result<Catalog, String> {
    let object: Map<String, Value> = serde_json::from_str(json).map_err(|error| format!("The catalog isn't a JSON object: {error}"))?;
    let mut sources = Vec::new();
    for (id, source) in object {
        match source {
            Value::String(source) => sources.push((id, source)),
            _ => return Err(format!("The message `{id}` isn't a string")),
        }
    }
    Catalog::new(sources)
}

fn arg_json(arg: &Arg) -> Value {
    match arg {
        Arg::Text(text) => json!(text),
        Arg::Integer(number) => json!(number),
        Arg::List(items) => json!(items),
    }
}

/// A message as documents carry it: `{"id": …, "args": {…}}`.
pub fn message_json(message: &Message) -> Value {
    let args: Map<String, Value> = message.args.iter().map(|(name, arg)| (name.clone(), arg_json(arg))).collect();
    json!({"id": message.id, "args": args})
}

fn arg(name: &str, value: &Value) -> Result<Arg, String> {
    let not_an_argument = || format!("The argument `{name}` is neither text, a whole number nor a list of text");
    match value {
        Value::String(text) => Ok(Arg::Text(text.clone())),
        Value::Number(number) => number.as_i64().map(Arg::Integer).ok_or_else(not_an_argument),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned).ok_or_else(not_an_argument))
            .collect::<Result<Vec<String>, String>>()
            .map(Arg::List),
        _ => Err(not_an_argument()),
    }
}

/// A message's arguments from the JSON object `message_json` writes them as.
pub fn message_args(value: &Value) -> Result<BTreeMap<String, Arg>, String> {
    let object = value.as_object().ok_or("A message's arguments aren't a JSON object")?;
    object.iter().map(|(name, value)| Ok((name.clone(), arg(name, value)?))).collect()
}

#[cfg(test)]
mod tests;
