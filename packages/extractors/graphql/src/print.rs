//! How declarations read: types, values, directives and arguments written as SDL writes them, on one line, so a
//! signature an extension writes reads like the built-in's.

use crate::syntax::{ConstValue, Directive, InputValue, TypeRef};

/// A type as SDL writes it: `[Post!]!`.
pub fn type_text(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Named(name) => name.clone(),
        TypeRef::List(inner) => format!("[{}]", type_text(inner)),
        TypeRef::NonNull(inner) => format!("{}!", type_text(inner)),
    }
}

/// A value as SDL writes it, a string always on one line: `{first: 10, order: [DESC]}`.
pub fn value_text(value: &ConstValue) -> String {
    match value {
        ConstValue::Int(text) | ConstValue::Float(text) | ConstValue::Enum(text) => text.clone(),
        ConstValue::String(text) => string_text(text),
        ConstValue::Boolean(value) => value.to_string(),
        ConstValue::Null => "null".to_owned(),
        ConstValue::Variable(name) => format!("${name}"),
        ConstValue::List(items) => format!("[{}]", items.iter().map(value_text).collect::<Vec<_>>().join(", ")),
        ConstValue::Object(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(name, value)| format!("{name}: {}", value_text(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// A string quoted, as a single-line SDL string.
fn string_text(text: &str) -> String {
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if c.is_control() => quoted.push_str(&format!("\\u{:04X}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// A directive's arguments without their parentheses: `fields: "id", resolvable: false`; empty without any.
pub fn arguments_text(directive: &Directive) -> String {
    directive
        .arguments
        .iter()
        .map(|(name, value)| format!("{name}: {}", value_text(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// An applied directive as SDL writes it: `@key(fields: "id")`.
pub fn directive_text(directive: &Directive) -> String {
    if directive.arguments.is_empty() {
        format!("@{}", directive.name)
    } else {
        format!("@{}({})", directive.name, arguments_text(directive))
    }
}

/// An argument or input field without its directives: `first: Int = 10`.
pub fn input_value_text(value: &InputValue) -> String {
    match &value.default {
        Some(default) => format!("{}: {} = {}", value.name, type_text(&value.ty), value_text(default)),
        None => format!("{}: {}", value.name, type_text(&value.ty)),
    }
}

/// An argument list as SDL writes it, `(first: Int = 10, after: String)`; empty without arguments.
pub fn argument_list_text(arguments: &[InputValue]) -> String {
    if arguments.is_empty() {
        return String::new();
    }
    format!("({})", arguments.iter().map(input_value_text).collect::<Vec<_>>().join(", "))
}
