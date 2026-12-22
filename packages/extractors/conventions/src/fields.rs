//! The shared `fields` section: data a built-in draws on its items. Each entry's key is the data key; `on` names the
//! kinds of item it is drawn on, as the extraction names them; and exactly one source gives its value: a source the
//! built-in reads, such as a documentation `tag`, or a CEL hook, `value`, which returns the value or null for none.
//!
//! ```json
//! {"fields": {"pii": {"on": ["column"], "tag": "pii"},
//!             "retentionDays": {"on": ["column"], "value": "has(field.tags.retention) ? int(field.tags.retention) : null"}}}
//! ```

use crate::constants::{MAX_FIELDS, ON, TAG, VALUE};
use crate::tags::{self, Tags};
use crate::{Environment, Hook, Meter, Problems, Scope, Ty, hook_source, identifier, only, pointer};
use serde_json::{Map, Value};
use std::sync::Arc;

/// A kind of item a built-in draws data fields on, as its extraction names it (`column`), with the data keys the
/// built-in already draws there, which a field can't replace, and what a hook on it sees.
pub struct Kind {
    pub name: &'static str,
    pub drawn: &'static [&'static str],
    pub scope: Scope,
}

/// What a built-in's `fields` may say: the kinds of item it draws data on, and what its hooks can call.
pub struct Spec<'e> {
    pub kinds: Vec<Kind>,
    pub environment: &'e Environment,
}

impl Spec<'_> {
    fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|kind| kind.name == name)
    }
}

/// Where a field's value comes from.
pub enum Source {
    /// A documentation tag (tier 1): `true` for the tag alone, its text when it has one.
    Tag(String),
    /// A CEL hook (tier 2): its value, or none for null.
    Hook(Box<Hook>),
}

/// One data field: its key, the kinds of item it is drawn on, and its source.
pub struct Field {
    pub key: String,
    pub on: Vec<String>,
    pub source: Source,
    /// Where it is written, for messages: its pointer into the definition.
    pub pointer: String,
}

impl Field {
    /// A field whose value is the documentation tag `tag` (tier 1), drawn on `on`.
    pub fn tag(key: &str, on: &[&str], tag: &str) -> Self {
        Field {
            key: key.to_owned(),
            on: on.iter().map(|kind| (*kind).to_owned()).collect(),
            source: Source::Tag(tag.to_owned()),
            pointer: format!("fields.{key}"),
        }
    }

    /// A field whose value is the hook `source` (tier 2), drawn on `on`, checked against what each kind's hooks see.
    pub fn hook(key: &str, on: &[&str], source: &str, spec: &Spec) -> Result<Self, Problems> {
        let at = format!("fields.{key}.value");
        let mut problems = Problems::default();
        let known = known(spec);
        if on.is_empty() {
            problems.push(&at, format!("A field is drawn on at least one kind: {known}"));
        }
        for name in on.iter().filter(|name| spec.kind(name).is_none()) {
            problems.push(&at, format!("No data fields are drawn on `{name}`; the kinds are {known}"));
        }
        problems.clone().or(())?;
        let scopes = scopes(on.iter().copied(), spec);
        let hook = spec.environment.compile(source, &at, &scopes, &Ty::Dyn);
        let hook = hook.map_err(|failure| problems.diagnostics(failure)).ok();
        problems.or(())?;
        Ok(Field {
            key: key.to_owned(),
            on: on.iter().map(|kind| (*kind).to_owned()).collect(),
            source: Source::Hook(Box::new(hook.expect("a hook without problems compiled"))),
            pointer: format!("fields.{key}"),
        })
    }

    /// Whether it is drawn on items of `kind`.
    pub fn applies(&self, kind: &str) -> bool {
        self.on.iter().any(|on| on == kind)
    }

    /// Its value for an item with documentation `tags` whose hooks see `variables`, charged to `meter`: none when its
    /// tag is absent or its hook returns null.
    pub fn value(&self, tags: &Tags, variables: &[(&str, &Value)], meter: &Arc<Meter>) -> Result<Option<Value>, Problems> {
        match &self.source {
            Source::Tag(tag) => Ok(tags::value(tags, tag)),
            Source::Hook(hook) => match hook.evaluate(variables, meter) {
                Ok(Value::Null) => Ok(None),
                Ok(value) => Ok(Some(value)),
                Err(failure) => {
                    let mut problems = Problems::default();
                    problems.diagnostics(failure);
                    Err(problems)
                }
            },
        }
    }
}

fn scopes<'k>(on: impl Iterator<Item = &'k str>, spec: &Spec) -> Vec<(&'k str, Scope)> {
    on.filter_map(|name| spec.kind(name).map(|kind| (name, kind.scope.clone())))
        .collect()
}

/// Reads the `fields` section at `at`: each entry checked, its hook compiled. Every problem is pushed, naming where.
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
/// with [`Field::tag`] or [`Field::hook`], before they're drawn; every problem is named, at each field's pointer.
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
        if let Source::Tag(tag) = &field.source
            && let Some(problem) = tag_problem(tag)
        {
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
        problems.push(at, format!("Expected an object with `{ON}` and one of `{TAG}` or `{VALUE}`"));
        return None;
    };
    only(entry, &[ON, TAG, VALUE], at, problems);
    let on = kinds(entry, key, at, spec, problems);
    let source = match (entry.get(TAG), entry.get(VALUE)) {
        (Some(_), Some(_)) => {
            problems.push(at, format!("A field has one source: `{TAG}` or `{VALUE}`, not both"));
            None
        }
        (None, None) => {
            problems.push(
                at,
                format!("A field needs a source: `{TAG}` (a documentation tag) or `{VALUE}` (a CEL hook)"),
            );
            None
        }
        (Some(tag), None) => tag_name(tag, &pointer(at, TAG), problems).map(Source::Tag),
        (None, Some(value)) => {
            let at = pointer(at, VALUE);
            let source = hook_source(value, &at, problems)?;
            let scopes = scopes(on.iter().map(String::as_str), spec);
            match spec.environment.compile(source, &at, &scopes, &Ty::Dyn) {
                Ok(hook) => Some(Source::Hook(Box::new(hook))),
                Err(failure) => {
                    problems.diagnostics(failure);
                    None
                }
            }
        }
    };
    if problems.0.len() > before {
        return None;
    }
    Some(Field {
        key: key.to_owned(),
        on,
        source: source?,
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
    use crate::constants::MAX_HOOK_LENGTH;
    use serde_json::json;

    fn spec(environment: &Environment) -> Spec<'_> {
        Spec {
            kinds: vec![
                Kind {
                    name: "column",
                    drawn: &["type"],
                    scope: Scope::default().with("name", Ty::String),
                },
                Kind {
                    name: "table",
                    drawn: &[],
                    scope: Scope::default().with("name", Ty::String),
                },
            ],
            environment,
        }
    }

    #[test]
    fn a_field_cant_replace_data_its_kind_already_draws() {
        let environment = Environment::new();
        let mut problems = Problems::default();
        let read = read(
            &json!({"type": {"on": ["column"], "tag": "type"}}),
            "/fields",
            &spec(&environment),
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
            &spec(&environment),
            &mut problems,
        );
        assert!(problems.is_empty(), "{problems}");
        assert_eq!(read.len(), 1);
    }

    #[test]
    fn a_hook_field_on_no_known_kind_isnt_compiled_unchecked() {
        let environment = Environment::new();
        let failure = Field::hook("x", &["colum"], "missing.variable", &spec(&environment)).err().unwrap();
        assert!(failure.0[0].message.contains("No data fields are drawn on `colum`"), "{failure}");
        let failure = Field::hook("x", &[], "name", &spec(&environment)).err().unwrap();
        assert!(failure.0[0].message.contains("at least one kind"), "{failure}");
        assert!(Field::hook("x", &["column"], "name", &spec(&environment)).is_ok());
    }

    #[test]
    fn a_hooks_length_is_in_characters_as_the_schema_counts_it() {
        let environment = Environment::new();
        let hook = |length: usize| json!({"x": {"on": ["column"], "value": format!("'{}'", "é".repeat(length - 2))}});
        let mut problems = Problems::default();
        assert_eq!(read(&hook(MAX_HOOK_LENGTH), "/fields", &spec(&environment), &mut problems).len(), 1);
        assert!(problems.is_empty(), "{problems}");
        read(&hook(MAX_HOOK_LENGTH + 1), "/fields", &spec(&environment), &mut problems);
        assert!(problems.0[0].message.contains("characters"), "{problems}");
    }

    #[test]
    fn check_rejects_fields_made_by_hand_as_read_rejects_the_definition_s() {
        let environment = Environment::new();
        let spec = spec(&environment);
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
