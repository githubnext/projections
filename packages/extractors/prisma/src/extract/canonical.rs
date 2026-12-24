//! A JSON value as one line with every object's keys in order, byte for byte what JavaScript's `JSON.stringify` writes
//! for it with its keys sorted, so an index's options are the same part of its ID as @githubnext/projections-prisma's.

use serde_json::Value;

/// The largest decimal exponent JavaScript writes a number with in plain notation (`1e21` is the first it doesn't).
const PLAIN_MAX_EXPONENT: i32 = 21;
/// The smallest decimal exponent JavaScript writes a number with in plain notation (`0.000001`; `1e-7` isn't).
const PLAIN_MIN_EXPONENT: i32 = -5;

/// `value` as JSON with every object's keys in JavaScript's order (by UTF-16 code unit), at every depth.
pub(super) fn canonical(value: &Value) -> String {
    let mut out = String::new();
    write(value, &mut out);
    out
}

fn write(value: &Value, out: &mut String) {
    match value {
        Value::Null | Value::Bool(_) | Value::String(_) => out.push_str(&value.to_string()),
        Value::Number(number) => out.push_str(&number_text(number.as_f64().unwrap_or(0.0))),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (at, key) in keys.into_iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                write(&map[key], out);
            }
            out.push('}');
        }
    }
}

/// A number as JavaScript writes it (Number::toString): its shortest round-trip digits, in plain notation for decimal
/// exponents from -6 to 20 (`70`, `0.5`, `0.000001`) and otherwise as `1e+21` or `1.5e-7`.
fn number_text(number: f64) -> String {
    if number == 0.0 {
        return "0".to_owned();
    }
    if number < 0.0 {
        return format!("-{}", number_text(-number));
    }
    // Rust writes the shortest round-trip digits in scientific notation: `1.5e0`, `7e1`, `1e-7`.
    let scientific = format!("{number:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let count = digits.len() as i32;
    // The position of the decimal point after the first digit, as ECMAScript's `n`.
    let point = exponent + 1;
    if count <= point && point <= PLAIN_MAX_EXPONENT {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= PLAIN_MAX_EXPONENT {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    } else if PLAIN_MIN_EXPONENT <= point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { String::new() } else { format!(".{rest}") };
        format!("{first}{rest}e{sign}{}", exponent.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_are_written_as_javascript_writes_them() {
        let cases = [
            (0.0, "0"),
            (70.0, "70"),
            (16.0, "16"),
            (-2.5, "-2.5"),
            (0.1, "0.1"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (1.5e-7, "1.5e-7"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e21, "1e+21"),
            (1.25e22, "1.25e+22"),
            (9007199254740993.0, "9007199254740992"),
        ];
        for (number, expected) in cases {
            assert_eq!(number_text(number), expected, "{number}");
        }
    }

    #[test]
    fn keys_are_sorted_at_every_depth_by_utf16_code_unit() {
        let value: Value =
            serde_json::from_str(r#"{"b":{"z":1.0,"a":[{"y":"\n","x":null}]},"a":"70","\ud83d\ude00":1,"\uff61":2}"#).unwrap();
        assert_eq!(
            canonical(&value),
            r#"{"a":"70","b":{"a":[{"x":null,"y":"\n"}],"z":1},"😀":1,"｡":2}"#
        );
        assert_eq!(canonical(&json!({"fillfactor": "70"})), r#"{"fillfactor":"70"}"#);
    }
}
