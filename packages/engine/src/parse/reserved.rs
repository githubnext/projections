//! Reserved forms ("Reserved forms" in the extractions contract): the names
//! the protocol reserves inside free-form data, which an extraction declares
//! in its `reservedForms` once its writer escaped and wrote them. The Engine
//! interprets no form. Its one part is syntactic: it escapes, as a writer
//! would have, each name an extraction doesn't declare, so a literal object an
//! older writer left alone is never read as a form.

use super::fields::{array, text};
use crate::model::{Datum, Fields};
use crate::{Failure, fail, pointer};

/// The field an extraction declares its reserved forms in.
pub const FIELD: &str = "reservedForms";

/// The reserved names, as the extractions contract lists them, in canonical
/// (sorted) order.
pub const NAMES: &[&str] = &["exactNumber"];

/// The reserved names an extraction declares: each known and declared once,
/// in canonical order.
pub fn declared(value: &serde_json::Value, path: &str) -> Result<Vec<&'static str>, Failure> {
    let mut names = Vec::new();
    for (index, item) in array(value, path)?.iter().enumerate() {
        let item_path = pointer(path, &index.to_string());
        let name = text(item, &item_path, true)?;
        let Some(known) = NAMES.iter().copied().find(|known| *known == name) else {
            return Err(fail(
                "unknown-reserved-form",
                &item_path,
                &format!("Unknown reserved form; the reserved names are {}", NAMES.join(", ")),
            ));
        };
        if names.contains(&known) {
            return Err(fail("duplicate-reserved-form", &item_path, "Each reserved form is declared once"));
        }
        names.push(known);
    }
    names.sort_unstable();
    Ok(names)
}

/// Escapes, in the values of `fields` (never `fields` itself, an item's `data`
/// or the extraction's `metadata`), every one-key object whose key is one of
/// `names` after zero or more `~`, by one more `~`, whatever its value, and
/// records in `escaped` each name it escaped.
pub(super) fn escape(fields: &mut Fields, names: &[&'static str], escaped: &mut Vec<&'static str>) {
    for value in fields.values_mut() {
        escape_value(value, names, escaped);
    }
}

fn escape_value(value: &mut Datum, names: &[&'static str], escaped: &mut Vec<&'static str>) {
    match value {
        Datum::Array(items) => {
            for item in items {
                escape_value(item, names, escaped);
            }
        }
        Datum::Object(fields) => {
            if let Some(name) = colliding(fields, names) {
                let (key, inner) = fields.pop_first().expect("a one-key object");
                fields.insert(format!("~{key}"), inner);
                if !escaped.contains(&name) {
                    escaped.push(name);
                }
            }
            escape(fields, names, escaped);
        }
        Datum::Null | Datum::Bool(_) | Datum::Number(_) | Datum::String(_) => {}
    }
}

/// The reserved name a one-key object's key is, after zero or more `~`.
fn colliding(fields: &Fields, names: &[&'static str]) -> Option<&'static str> {
    if fields.len() != 1 {
        return None;
    }
    let name = fields.keys().next()?.trim_start_matches('~');
    names.iter().copied().find(|known| *known == name)
}

/// A one-key object whose key is a reserved name after one or more `~`, with
/// one `~` stripped: the object as its document wrote it. Anything else as it
/// is. Only `value` itself, as a basis (an object of named string parts) needs.
pub(crate) fn unescaped(value: serde_json::Value) -> serde_json::Value {
    let serde_json::Value::Object(object) = value else {
        return value;
    };
    let escaped = object.len() == 1
        && object
            .keys()
            .next()
            .is_some_and(|key| key.starts_with('~') && NAMES.contains(&key.trim_start_matches('~')));
    if escaped {
        let (key, inner) = object.into_iter().next().expect("one key");
        let mut plain = serde_json::Map::new();
        plain.insert(key[1..].to_owned(), inner);
        return serde_json::Value::Object(plain);
    }
    serde_json::Value::Object(object)
}

/// A name as its document wrote it, when it is the only key of its object
/// and a reserved name escaped once or more: one `~` stripped.
pub(crate) fn unescaped_name<'a>(name: &'a str, only: bool) -> &'a str {
    match name.strip_prefix('~') {
        Some(rest) if only && NAMES.contains(&rest.trim_start_matches('~')) => rest,
        _ => name,
    }
}
