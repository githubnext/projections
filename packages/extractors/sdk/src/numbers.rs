//! Numbers as documents write them, which the Engine can't always hold. It
//! holds integers to JavaScript's safe-integer range (±9007199254740991), but
//! documents bound `int64` values by `9223372036854775807`. [`parse`] reads a
//! document's JSON with every number exact: 64-bit integers as themselves, and
//! an integer past even those as its digits, in a string marked as an
//! integer's ([`big_integer`]). [`for_engine`] writes a value the Engine can
//! hold, each number past its range as a string of the number's digits, which
//! `extraction` does for every extraction, so a reader can copy what a
//! document says (a YAML manifest's `maximum: 9223372036854775807`) as it is.

use serde_json::{Map, Value};

/// Marks a string holding an integer's digits: a private-use character no document's text is expected to start with.
const INTEGER: char = '\u{E000}';

/// The largest integer JavaScript holds exactly, `Number.MAX_SAFE_INTEGER`, as the Engine checks numbers against it.
const SAFE_INTEGER: u64 = (1 << 53) - 1;

/// `value` as the Engine holds it, at any depth: a number past JavaScript's safe-integer range (an integer, or a float
/// with no fraction, such as `1e300`), and an integer [`parse`] kept as its digits, as a string of the number's digits.
/// Every other value is unchanged.
pub fn for_engine(value: Value) -> Value {
    match value {
        Value::Number(number) if !safe(&number) => Value::String(number.to_string()),
        Value::String(text) => match big_integer_digits(&text) {
            Some(digits) => Value::String(digits.to_owned()),
            None => Value::String(text),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(for_engine).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, for_engine(value)))
                .collect::<Map<_, _>>(),
        ),
        other => other,
    }
}

/// Whether the Engine holds `number` as it is: a safe integer, or a float with a fraction or within the safe range.
fn safe(number: &serde_json::Number) -> bool {
    if let Some(integer) = number.as_i64() {
        return integer.unsigned_abs() <= SAFE_INTEGER;
    }
    if number.is_u64() {
        return false;
    }
    number
        .as_f64()
        .is_some_and(|float| float.fract() != 0.0 || float.abs() <= SAFE_INTEGER as f64)
}

/// The digits of a marked string ([`big_integer`]) that holds an integer, and nothing else.
fn big_integer_digits(text: &str) -> Option<&str> {
    let digits = text.strip_prefix(INTEGER)?;
    let unsigned = digits.strip_prefix('-').unwrap_or(digits);
    (!unsigned.is_empty() && unsigned.bytes().all(|byte| byte.is_ascii_digit())).then_some(digits)
}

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn an_extraction_writes_numbers_past_javascripts_safe_range_as_their_digits() {
        let document = super::parse(r#"{"huge": 123456789012345678901234567890, "text": "\uE000 not digits"}"#).unwrap();
        let data = json!({
            "bounds": [i64::MIN, 9_223_372_036_854_775_000_i64, u64::MAX, 1e300, -1e300],
            "safe": [9_007_199_254_740_991_i64, -9_007_199_254_740_991_i64, 1.5, 1e15, 0],
            "huge": document["huge"],
            "text": document["text"],
        });
        let extraction = crate::extraction(
            "architecture/v0",
            vec![json!({"id": "a", "kind": "node", "label": "a", "confidence": "authoritative", "data": data})],
            vec![{
                let mut edge = crate::relationship("edge", "a", "a");
                edge["data"] = json!({"weight": 9_007_199_254_740_992_u64});
                edge
            }],
            Some(json!({"limit": -9_007_199_254_740_992_i64})),
        );
        let data = &extraction["entities"][0]["data"];
        assert_eq!(
            data["bounds"],
            json!([
                "-9223372036854775808",
                "9223372036854775000",
                "18446744073709551615",
                "1e+300",
                "-1e+300"
            ])
        );
        assert_eq!(
            data["safe"],
            json!([9_007_199_254_740_991_i64, -9_007_199_254_740_991_i64, 1.5, 1e15, 0])
        );
        assert_eq!(data["huge"], "123456789012345678901234567890");
        assert_eq!(data["text"], document["text"], "only a marked integer's digits are unmarked");
        assert_eq!(extraction["relationships"][0]["data"]["weight"], "9007199254740992");
        assert_eq!(extraction["metadata"]["limit"], "-9007199254740992");
        projections_engine::normalize(&extraction, "").unwrap();
    }
}
