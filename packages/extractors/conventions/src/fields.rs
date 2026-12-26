//! The shared `fields` section: data a built-in draws on its items. Each entry's key is the data key; `on` names the
//! kinds of item it is drawn on, as the extraction names them; and `tag` names the documentation tag that gives its
//! value. Anything a tag can't say is a stage in the team's own extractor, in its own language.
//!
//! ```json
//! {"fields": {"pii": {"on": ["column"], "tag": "pii"}}}
//! ```

use crate::constants::{MAX_FIELDS, ON, TAG, VALUE};
use crate::tags::{self, Tags};
use crate::{Problems, identifier, only, pointer, removed};
use serde_json::{Map, Value};

/// A kind of item a built-in draws data fields on, as its extraction names it (`column`), with the data keys the
/// built-in already draws there, which a field can't replace.
pub struct Kind {
    pub name: &'static str,
    pub drawn: &'static [&'static str],
}

/// What a built-in's `fields` may say: the kinds of item it draws data on.
pub struct Spec {
    pub kinds: Vec<Kind>,
}

impl Spec {
    fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|kind| kind.name == name)
    }
}

/// One data field: its key, the kinds of item it is drawn on, and the documentation tag that gives its value.
pub struct Field {
    pub key: String,
    pub on: Vec<String>,
    pub tag: String,
    /// Where it is written, for messages: its pointer into the definition.
    pub pointer: String,
}

impl Field {
    /// A field whose value is the documentation tag `tag`, drawn on `on`.
    pub fn tag(key: &str, on: &[&str], tag: &str) -> Self {
        Field {
            key: key.to_owned(),
            on: on.iter().map(|kind| (*kind).to_owned()).collect(),
            tag: tag.to_owned(),
            pointer: format!("fields.{key}"),
        }
    }

    /// Whether it is drawn on items of `kind`.
    pub fn applies(&self, kind: &str) -> bool {
        self.on.iter().any(|on| on == kind)
    }

    /// Its value for an item with documentation `tags`: `true` for the tag alone, its text when it has one, none
    /// without the tag.
    pub fn value(&self, tags: &Tags) -> Option<Value> {
        tags::value(tags, &self.tag)
    }
}

/// Reads the `fields` section at `at`: each entry checked. Every problem is pushed, naming where.
pub fn read(value: &Value, at: &str, spec: &Spec, problems: &mut Problems) -> Vec<Field> {
    let Some(entries) = value.as_object() else {
        problems.push(at, "Expected an object of fields, each by its data key");
        return vec![];
    };
    if entries.len() > MAX_FIELDS {
        problems.push(at, format!("At most {MAX_FIELDS} fields"));
        return vec![];
    }
    entries
        .iter()
        .filter_map(|(key, entry)| field(key, entry, &pointer(at, key), spec, problems))
        .collect()
}

/// Checks `fields` as [`read`] checks a definition's: each key a data key, given once, drawn on a nonempty list of the
/// kinds `spec` names that don't already draw it, each listed once, and each tag a tag's name. For fields made by hand,
/// with [`Field::tag`], before they're drawn; every problem is named, at each field's pointer.
pub fn check<'f>(fields: impl IntoIterator<Item = &'f Field>, spec: &Spec) -> Result<(), Problems> {
    let fields: Vec<&Field> = fields.into_iter().collect();
    let mut problems = Problems::default();
    if fields.len() > MAX_FIELDS {
        problems.push("fields", format!("At most {MAX_FIELDS} fields"));
        return problems.or(());
    }
    for (index, field) in fields.iter().enumerate() {
        let at = &field.pointer;
        if let Some(problem) = key_problem(&field.key) {
            problems.push(at, problem);
        }
        if fields[..index].iter().any(|earlier| earlier.key == field.key) {
            problems.push(at, format!("The field `{}` is given twice", field.key));
        }
        let on = pointer(at, ON);
        if field.on.is_empty() {
            problems.push(&on, empty_on(spec));
        }
        for (index, name) in field.on.iter().enumerate() {
            if let Some(problem) = kind_problem(name, &field.key, &field.on[..index], spec) {
                problems.push(&pointer(&on, &index.to_string()), problem);
            }
        }
        if let Some(problem) = tag_problem(&field.tag) {
            problems.push(&pointer(at, TAG), problem);
        }
    }
    problems.or(())
}

fn field(key: &str, entry: &Value, at: &str, spec: &Spec, problems: &mut Problems) -> Option<Field> {
    let before = problems.0.len();
    if let Some(problem) = key_problem(key) {
        problems.push(at, problem);
    }
    let Some(entry) = entry.as_object() else {
        problems.push(at, format!("Expected an object with `{ON}` and `{TAG}`"));
        return None;
    };
    if entry.contains_key(VALUE) {
        problems.push(&pointer(at, VALUE), removed(VALUE));
    }
    only(entry, &[ON, TAG, VALUE], at, problems);
    let on = kinds(entry, key, at, spec, problems);
    let tag = match entry.get(TAG) {
        Some(tag) => tag_name(tag, &pointer(at, TAG), problems),
        None if entry.contains_key(VALUE) => None,
        None => {
            problems.push(at, format!("A field needs `{TAG}`: the documentation tag that gives its value"));
            None
        }
    };
    if problems.0.len() > before {
        return None;
    }
    Some(Field {
        key: key.to_owned(),
        on,
        tag: tag?,
        pointer: at.to_owned(),
    })
}

/// The kinds `on` names, each one the built-in draws data on and doesn't already draw `key` on.
fn kinds(entry: &Map<String, Value>, key: &str, at: &str, spec: &Spec, problems: &mut Problems) -> Vec<String> {
    let at = pointer(at, ON);
    let Some(on) = entry.get(ON).and_then(Value::as_array).filter(|on| !on.is_empty()) else {
        problems.push(&at, empty_on(spec));
        return vec![];
    };
    let mut kinds: Vec<String> = Vec::new();
    for (index, name) in on.iter().enumerate() {
        let at = pointer(&at, &index.to_string());
        let Some(name) = name.as_str() else {
            problems.push(&at, format!("Expected a kind: {}", known(spec)));
            continue;
        };
        match kind_problem(name, key, &kinds, spec) {
            Some(problem) => problems.push(&at, problem),
            None => kinds.push(name.to_owned()),
        }
    }
    kinds
}

/// The kinds `spec` names, for messages.
fn known(spec: &Spec) -> String {
    spec.kinds
        .iter()
        .map(|kind| format!("`{}`", kind.name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What's wrong with a field drawn on no kinds.
fn empty_on(spec: &Spec) -> String {
    format!("Expected a nonempty list of the kinds of item it is drawn on: {}", known(spec))
}

/// What's wrong with a data key, if anything: it's a letter, then letters, digits, `_`, `-` or `.`.
fn key_problem(key: &str) -> Option<String> {
    (!identifier(key)).then(|| format!("`{key}` isn't a data key: a letter, then letters, digits, `_`, `-` or `.`"))
}

/// What's wrong with drawing the field `key` on the kind `name` after the kinds `listed`, if anything: the kind is one
/// `spec` names, doesn't already draw `key` and isn't listed twice.
fn kind_problem(name: &str, key: &str, listed: &[String], spec: &Spec) -> Option<String> {
    match spec.kind(name) {
        None => Some(format!("No data fields are drawn on `{name}`; the kinds are {}", known(spec))),
        Some(kind) if kind.drawn.contains(&key) => Some(format!(
            "A {name} already has data `{key}`, which the built-in draws; name the field something else"
        )),
        Some(_) if listed.iter().any(|kind| kind == name) => Some(format!("`{name}` is listed twice")),
        Some(_) => None,
    }
}

/// A tag's name: written without its `@`.
fn tag_name(tag: &Value, at: &str, problems: &mut Problems) -> Option<String> {
    let Some(name) = tag.as_str() else {
        problems.push(at, "Expected a tag's name, such as `pii` for `@pii`");
        return None;
    };
    match tag_problem(name) {
        Some(problem) => {
            problems.push(at, problem);
            None
        }
        None => Some(name.to_owned()),
    }
}

/// What's wrong with a tag's name, if anything: it's written without its `@`, and is a letter, then letters, digits,
/// `_`, `-` or `.`.
fn tag_problem(name: &str) -> Option<String> {
    if let Some(bare) = name.strip_prefix('@') {
        return Some(format!("Write the tag without its `@`: `{bare}`"));
    }
    (!identifier(name)).then(|| format!("`{name}` isn't a tag: a letter, then letters, digits, `_`, `-` or `.`"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec() -> Spec {
        Spec {
            kinds: vec![
                Kind {
                    name: "column",
                    drawn: &["type"],
                },
                Kind { name: "table", drawn: &[] },
            ],
        }
    }

    #[test]
    fn a_field_cant_replace_data_its_kind_already_draws() {
        let mut problems = Problems::default();
        let read = read(
            &json!({"type": {"on": ["column"], "tag": "type"}}),
            "/fields",
            &spec(),
            &mut problems,
        );
        assert!(read.is_empty());
        assert_eq!(problems.0[0].pointer, "/fields/type/on/0");
        assert!(problems.0[0].message.contains("already has data `type`"), "{problems}");
        // A kind that doesn't draw it takes it.
        let mut problems = Problems::default();
        let read = super::read(
            &json!({"type": {"on": ["table"], "tag": "type"}}),
            "/fields",
            &spec(),
            &mut problems,
        );
        assert!(problems.is_empty(), "{problems}");
        assert_eq!(read.len(), 1);
    }

    #[test]
    fn a_value_hook_is_refused_pointing_at_a_stage() {
        let mut problems = Problems::default();
        let read = read(
            &json!({"x": {"on": ["column"], "value": "field.name"}}),
            "/fields",
            &spec(),
            &mut problems,
        );
        assert!(read.is_empty());
        assert_eq!(problems.0.len(), 1, "{problems}");
        assert_eq!(problems.0[0].pointer, "/fields/x/value");
        assert!(problems.0[0].message.contains("stage"), "{problems}");
    }

    #[test]
    fn check_rejects_fields_made_by_hand_as_read_rejects_the_definition_s() {
        let spec = spec();
        for (field, written) in [
            (
                Field::tag("type", &["column"], "type"),
                json!({"type": {"on": ["column"], "tag": "type"}}),
            ),
            (Field::tag("x", &["colum"], "x"), json!({"x": {"on": ["colum"], "tag": "x"}})),
            (Field::tag("x", &[], "x"), json!({"x": {"on": [], "tag": "x"}})),
            (
                Field::tag("x", &["table", "table"], "x"),
                json!({"x": {"on": ["table", "table"], "tag": "x"}}),
            ),
            (Field::tag("x", &["table"], "@x"), json!({"x": {"on": ["table"], "tag": "@x"}})),
            (Field::tag("x", &["table"], "1x"), json!({"x": {"on": ["table"], "tag": "1x"}})),
            (Field::tag("1x", &["table"], "x"), json!({"1x": {"on": ["table"], "tag": "x"}})),
        ] {
            let mut read_problems = Problems::default();
            read(&written, "/fields", &spec, &mut read_problems);
            let checked = check([&field], &spec).expect_err(&written.to_string());
            let messages = |problems: &Problems| problems.0.iter().map(|problem| problem.message.clone()).collect::<Vec<_>>();
            assert_eq!(messages(&checked), messages(&read_problems), "{written}");
        }
        let fields = [Field::tag("x", &["table"], "x"), Field::tag("x", &["column"], "y")];
        assert!(check(&fields, &spec).unwrap_err().0[0].message.contains("given twice"));
        assert!(check(&fields[..1], &spec).is_ok());
    }
}
