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
/// document wrote it, and an integer past 64 bits as the nearest number JSON holds.
pub fn literal(value: &Value) -> Value {
    serde_json::from_str(&text(value)).unwrap_or_else(|_| value.clone())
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
}
