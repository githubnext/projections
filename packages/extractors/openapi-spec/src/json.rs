//! A document's JSON, read with every number as it is written. The Engine's
//! JSON reader holds numbers to JavaScript's safe-integer range, but documents
//! bound `int64` values by `9223372036854775807`: those read exactly as 64-bit
//! integers, and an integer past even those keeps its digits: as a string
//! marked as an integer's (`big_integer`), which the extraction writes as the
//! number it is.

use serde_json::Value;

/// Marks a string holding an integer's digits: a private-use character no document's text is expected to start with.
const INTEGER: char = '\u{E000}';

/// The digits of an integer past 64 bits, which `parse` keeps as a marked string; `None` for any other value.
pub fn big_integer(value: &Value) -> Option<&str> {
    value.as_str()?.strip_prefix(INTEGER)
}

/// `value` as compact JSON, an integer past 64 bits (`big_integer`) as the number it is, at any depth.
pub fn text(value: &Value) -> String {
    if let Some(digits) = big_integer(value) {
        return digits.to_owned();
    }
    match value {
        Value::Array(items) => format!("[{}]", items.iter().map(text).collect::<Vec<_>>().join(",")),
        Value::Object(fields) => {
            let fields = fields
                .iter()
                .map(|(key, value)| format!("{}:{}", Value::from(key.as_str()), text(value)));
            format!("{{{}}}", fields.collect::<Vec<_>>().join(","))
        }
        other => other.to_string(),
    }
}

/// `source` as JSON, every integer exact: past 64 bits, its digits as a marked string (`big_integer`).
pub fn parse(source: &str) -> serde_json::Result<Value> {
    serde_json::from_str(&quoted_big_integers(source))
}

/// `source` with each integer literal no 64-bit integer holds written as a string of its digits.
fn quoted_big_integers(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    let mut characters = source.char_indices().peekable();
    let (mut quoted, mut escaped) = (false, false);
    while let Some((start, character)) = characters.next() {
        if quoted {
            (quoted, escaped) = (escaped || character != '"', !escaped && character == '\\');
            result.push(character);
            continue;
        }
        if character != '-' && !character.is_ascii_digit() {
            quoted = character == '"';
            result.push(character);
            continue;
        }
        let mut end = start + character.len_utf8();
        while let Some(&(at, next)) = characters.peek() {
            if !(next.is_ascii_digit() || matches!(next, '.' | 'e' | 'E' | '+' | '-')) {
                break;
            }
            end = at + next.len_utf8();
            characters.next();
        }
        let number = &source[start..end];
        let integer = number.bytes().all(|byte| byte == b'-' || byte.is_ascii_digit());
        if integer && number.parse::<i64>().is_err() && number.parse::<u64>().is_err() && number.len() > 1 {
            result.push('"');
            result.push(INTEGER);
            result.push_str(number);
            result.push('"');
        } else {
            result.push_str(number);
        }
    }
    result
}
