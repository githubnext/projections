//! Literal JSON (an extractor's own text, read by a parser of its own) and the form [`crate::numbers::parse`] reads,
//! which an extraction's `data` holds: [`mark_data`] turns the one into the other, and [`literal`] back.

use crate::numbers::{parse, text};
use serde_json::Value;

/// Each of `entities`' `data`, built of literal strings (names and versions a lockfile parser of its own read), in the
/// form [`parse`] reads, which the extraction's writer writes: a string that starts with the integer mark gains a second
/// one, so it's written as it was read, never as a number.
pub fn mark_data(entities: &mut [Value]) {
    for entity in entities {
        if let Some(data) = entity.get_mut("data")
            && let Ok(marked) = parse(&data.to_string())
        {
            *data = marked;
        }
    }
}

/// `value`, in the form [`parse`] reads (a document parsed with `parse_yaml`, say), as literal JSON: each string as its
/// document wrote it, and an integer past 64 bits as the nearest number JSON holds, which for one past any float's
/// range is the largest float of its sign. Each value is converted alone, so one such integer leaves the rest literal.
pub fn literal(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(literal).collect()),
        // `parse` leaves keys as written.
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, value)| (key.clone(), literal(value))).collect()),
        leaf => {
            let written = text(leaf);
            serde_json::from_str(&written).unwrap_or_else(|_| saturated(&written))
        }
    }
}

/// The largest float of the sign of `digits`, an integer past any float's range.
fn saturated(digits: &str) -> Value {
    if digits.starts_with('-') {
        Value::from(f64::MIN)
    } else {
        Value::from(f64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn literal_data_marked_is_written_as_it_was_read_and_parsed_data_reads_back_literal() {
        let mut entities = vec![
            json!({"id": "a", "data": {"version": "\u{E000}123", "name": "acme"}}),
            json!({"id": "b"}),
        ];
        mark_data(&mut entities);
        // The mark doubled, which the writer and `text` remove again.
        assert_eq!(entities[0]["data"]["version"], "\u{E000}\u{E000}123");
        assert_eq!(text(&entities[0]["data"]), "{\"name\":\"acme\",\"version\":\"\u{E000}123\"}");
        assert_eq!(entities[1], json!({"id": "b"}));
        let parsed = parse(r#"{"version": "\uE000123", "count": 2}"#).unwrap();
        assert_eq!(literal(&parsed), json!({"version": "\u{E000}123", "count": 2}));
    }

    #[test]
    fn an_integer_past_any_float_saturates_and_leaves_the_rest_literal() {
        let wide = "9".repeat(400);
        let parsed = parse(&format!(
            r#"{{"wide": {wide}, "narrow": -{wide}, "name": "\uE000123", "list": ["\uE0007"]}}"#
        ))
        .unwrap();
        assert_eq!(
            literal(&parsed),
            json!({"wide": f64::MAX, "narrow": f64::MIN, "name": "\u{E000}123", "list": ["\u{E000}7"]})
        );
    }
}
