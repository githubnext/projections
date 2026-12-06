//! A document's JSON, read with every number as it is written. The Engine's
//! JSON reader holds numbers to JavaScript's safe-integer range, but documents
//! bound `int64` values by `9223372036854775807`: those read exactly as 64-bit
//! integers, and an integer past even those is kept as its decimal text.

use serde_json::Value;

/// `source` as JSON, every integer exact: past 64 bits, its digits as a string.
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
            result.push_str(number);
            result.push('"');
        } else {
            result.push_str(number);
        }
    }
    result
}
