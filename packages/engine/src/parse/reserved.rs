//! Reserved forms ("Reserved forms" in the extractions contract): the names
//! the protocol reserves inside free-form data. SDK output writers escape a
//! real one-key object whose key is one of them with one more `~`. The Engine
//! interprets no form and escapes nothing; it only reads what an extractor
//! wrote about its data (a volatile path, a spread, a generated value's basis)
//! through the escape its writer added.

/// The reserved names, as the extractions contract lists them, in canonical
/// (sorted) order.
pub(crate) const NAMES: &[&str] = &["exactNumber"];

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
