//! A class's header and body: its name, and each method with its decorators, parameters and return type. Properties
//! are skipped, ending where TypeScript ends them (a `;`, or a line break where the statement can't go on).

use super::ends::{body_start, property_end};
use super::{Class, Decorator, Method, Parameter, decorator};
use crate::lexer::{Kind, Token};
use crate::syntax::{closing, skip_angles, split, written};

/// Words that modify a member rather than name it, when a name follows them.
const MODIFIERS: [&str; 13] = [
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "async",
    "abstract",
    "override",
    "declare",
    "accessor",
    "get",
    "set",
    "export",
];

/// The class whose `class` keyword is at `at`, with `decorators`, and the index after its body.
pub(super) fn class(tokens: &[Token], at: usize, decorators: Vec<Decorator>) -> (Class, usize) {
    let mut index = at + 1;
    let named = tokens
        .get(index)
        .filter(|token| token.kind == Kind::Ident && !matches!(token.text.as_str(), "extends" | "implements"));
    let name = named.map(|token| token.text.clone()).unwrap_or_default();
    if named.is_some() {
        index += 1;
    }
    let mut class = Class {
        name,
        line: tokens[at].line,
        decorators,
        methods: Vec::new(),
        extends: None,
    };
    let Some(open) = body(tokens, index) else {
        return (class, index);
    };
    class.extends = heritage(&tokens[skip_angles(tokens, index).min(open)..open]);
    let Some(close) = closing(tokens, open) else {
        return (class, tokens.len());
    };
    class.methods = methods(&tokens[open + 1..close]);
    (class, close + 1)
}

/// The `extends` clause among a class's heritage clauses, as written.
fn heritage(tokens: &[Token]) -> Option<String> {
    let start = tokens.iter().position(|token| token.is_word("extends"))? + 1;
    let mut depth = 0usize;
    let mut end = tokens.len();
    for (index, token) in tokens.iter().enumerate().skip(start) {
        match token.text.as_str() {
            "(" | "[" | "{" | "<" if token.kind == Kind::Punct => depth += 1,
            ")" | "]" | "}" | ">" if token.kind == Kind::Punct => depth = depth.saturating_sub(1),
            "implements" if depth == 0 && token.kind == Kind::Ident => {
                end = index;
                break;
            }
            _ => {}
        }
    }
    Some(written(&tokens[start..end]))
}

/// The index of the `{` that opens the class body, past its type parameters and heritage clauses.
fn body(tokens: &[Token], from: usize) -> Option<usize> {
    let (mut depth, mut angle) = (0usize, 0usize);
    for (index, token) in tokens.iter().enumerate().skip(from) {
        if token.kind != Kind::Punct {
            continue;
        }
        match token.text.as_str() {
            "{" if depth == 0 && angle == 0 => return Some(index),
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.checked_sub(1)?,
            "<" => angle += 1,
            ">" => angle = angle.saturating_sub(1),
            ";" if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// Whether `token` can begin a member's name.
fn starts_name(token: Option<&Token>) -> bool {
    token.is_some_and(|token| matches!(token.kind, Kind::Ident | Kind::Str | Kind::Number) || token.is("[") || token.is("*"))
}

/// The methods of a class body.
fn methods(tokens: &[Token]) -> Vec<Method> {
    let mut methods = Vec::new();
    let mut pending: Vec<Decorator> = Vec::new();
    let (mut at, mut is_static) = (0, false);
    while at < tokens.len() {
        let token = &tokens[at];
        if token.is("@") {
            if let Some((decorator, next)) = decorator(tokens, at) {
                pending.push(decorator);
                at = next;
                continue;
            }
        }
        if token.is_word("static") && tokens.get(at + 1).is_some_and(|next| next.is("{")) {
            at = closing(tokens, at + 1).map_or(tokens.len(), |close| close + 1);
            pending.clear();
            continue;
        }
        if token.kind == Kind::Ident && MODIFIERS.contains(&token.text.as_str()) && starts_name(tokens.get(at + 1)) {
            is_static |= token.text == "static";
            at += 1;
            continue;
        }
        if token.is("*") || token.is(";") {
            at += 1;
            continue;
        }
        let Some((name, after)) = name(tokens, at) else {
            pending.clear();
            is_static = false;
            at += 1;
            continue;
        };
        let line = token.line;
        let mut index = after;
        if tokens.get(index).is_some_and(|next| next.is("?") || next.is("!")) {
            index += 1;
        }
        index = skip_angles(tokens, index);
        let decorators = std::mem::take(&mut pending);
        if tokens.get(index).is_some_and(|next| next.is("(")) {
            let (method, next) = method(tokens, index, name, line, decorators, is_static);
            methods.push(method);
            at = next;
        } else {
            at = property_end(tokens, index);
        }
        is_static = false;
    }
    methods
}

/// The member name at `at`, as written, and the index after it.
fn name(tokens: &[Token], at: usize) -> Option<(String, usize)> {
    let token = &tokens[at];
    match token.kind {
        Kind::Ident | Kind::Number => Some((token.text.clone(), at + 1)),
        Kind::Str => Some((token.value.clone().unwrap_or_default(), at + 1)),
        Kind::Punct if token.is("[") => {
            let close = closing(tokens, at)?;
            Some((written(&tokens[at..=close]), close + 1))
        }
        _ => None,
    }
}

/// The method whose parameters open at `open`, and the index after its body (or its `;`).
fn method(tokens: &[Token], open: usize, name: String, line: usize, decorators: Vec<Decorator>, is_static: bool) -> (Method, usize) {
    let close = closing(tokens, open).unwrap_or(tokens.len());
    let parameters = split(&tokens[(open + 1).min(close)..close], true)
        .into_iter()
        .map(parameter)
        .collect();
    let mut index = close + 1;
    let mut returns = None;
    if tokens.get(index).is_some_and(|token| token.is(":")) {
        let start = body_start(tokens, index + 1);
        returns = Some(written(&tokens[index + 1..start]));
        index = start;
    }
    let next = match tokens.get(index) {
        Some(token) if token.is("{") => closing(tokens, index).map_or(tokens.len(), |close| close + 1),
        Some(token) if token.is(";") => index + 1,
        _ => index,
    };
    let method = Method {
        name,
        line,
        decorators,
        parameters,
        returns,
        is_static,
    };
    (method, next)
}

/// A parameter: its decorators, then the rest as written.
fn parameter(tokens: &[Token]) -> Parameter {
    let mut decorators = Vec::new();
    let mut at = 0;
    while tokens.get(at).is_some_and(|token| token.is("@")) {
        let Some((decorator, next)) = decorator(tokens, at) else {
            break;
        };
        decorators.push(decorator);
        at = next;
    }
    Parameter {
        decorators,
        text: written(&tokens[at.min(tokens.len())..]),
    }
}
