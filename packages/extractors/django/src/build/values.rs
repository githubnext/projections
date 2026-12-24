//! Values as data: what a migration's literals, names and calls say, never evaluated.

use crate::migrations::{path, setting};
use crate::python::{Call, Expr, render};
use serde_json::{Map, Value, json};

/// A value as data: literals as JSON, names and calls as what they name,
/// anything else as its source text. Never evaluated.
pub fn value(expr: &Expr) -> Value {
    match expr {
        Expr::Str(text) => json!(text),
        Expr::Number(text) => {
            let plain = text.replace('_', "");
            let digits = plain.strip_prefix('-').unwrap_or(&plain);
            let integer = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
            // Every integer exactly, past 64 bits as its digits; the extraction writes one past JavaScript's
            // safe-integer range as an exact number.
            plain
                .parse::<i64>()
                .map(Value::from)
                .ok()
                .or_else(|| plain.parse::<u64>().ok().map(Value::from))
                .or_else(|| integer.then(|| projections_extractor_sdk::numbers::parse(&plain).ok()).flatten())
                .or_else(|| plain.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number))
                .unwrap_or_else(|| json!({"expression": text}))
        }
        Expr::Bool(value) => json!(value),
        Expr::None => Value::Null,
        Expr::Name(path) => match setting(expr) {
            Some(name) => json!({"setting": name}),
            None => json!({"callable": path}),
        },
        Expr::Call(call) => {
            let mut called = Map::new();
            called.insert(
                "call".into(),
                json!(path(&call.function).map_or_else(|| render(&call.function), str::to_owned)),
            );
            if !call.args.is_empty() {
                called.insert("args".into(), Value::Array(call.args.iter().map(value).collect()));
            }
            if !call.kwargs.is_empty() {
                called.insert("kwargs".into(), keywords(&call.kwargs, &[]));
            }
            Value::Object(called)
        }
        Expr::List(items) | Expr::Tuple(items) if items.iter().any(|item| matches!(item, Expr::Starred(_))) => {
            json!({"expression": render(expr)})
        }
        Expr::List(items) | Expr::Tuple(items) | Expr::Set(items) => Value::Array(items.iter().map(value).collect()),
        Expr::Dict(pairs) if pairs.iter().all(|(key, _)| key.as_str().is_some()) => Value::Object(
            pairs
                .iter()
                .map(|(key, item)| (key.as_str().unwrap_or_default().to_owned(), value(item)))
                .collect(),
        ),
        Expr::Dict(pairs) => json!({"items": pairs.iter().map(|(k, v)| json!([value(k), value(v)])).collect::<Vec<_>>()}),
        Expr::Attribute(..) | Expr::Sum(..) | Expr::Starred(_) | Expr::Comprehension(_) | Expr::Opaque(_) => {
            json!({"expression": render(expr)})
        }
    }
}

pub(super) fn keywords(kwargs: &[(String, Expr)], except: &[&str]) -> Value {
    Value::Object(
        kwargs
            .iter()
            .filter(|(key, _)| !except.contains(&key.as_str()))
            .map(|(key, item)| (key.clone(), value(item)))
            .collect(),
    )
}

pub(super) fn flag(call: &Call, name: &str, default: bool) -> bool {
    call.kwarg(name).and_then(Expr::as_bool).unwrap_or(default)
}

pub(super) fn definition(call: &Call) -> Value {
    json!({
        "class": path(&call.function).map_or_else(|| render(&call.function), str::to_owned),
        "args": call.args.iter().map(value).collect::<Vec<_>>(),
        "options": keywords(&call.kwargs, &["name", "fields"]),
    })
}
