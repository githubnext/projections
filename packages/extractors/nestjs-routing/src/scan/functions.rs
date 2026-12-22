//! The functions a file declares by name and the calls that pass names to functions: together they tell what a value,
//! such as the application `NestFactory.create` returns, is passed to.

use super::{Function, Invocation, decorator};
use crate::constants::{HEADS, PARAMETER_MODIFIERS};
use crate::lexer::{Kind, Token};
use crate::syntax::{Expr, arguments, closing, skip_angles, split};
use std::ops::Range;

/// The functions `tokens` declare by name, and the calls that pass a name or a member to a function.
pub fn functions(tokens: &[Token]) -> (Vec<Function>, Vec<Invocation>) {
    let (mut functions, mut invocations) = (Vec::new(), Vec::new());
    for (at, token) in tokens.iter().enumerate() {
        let arrow = tokens.get(at + 1).is_some_and(|next| next.is("=>"));
        if token.kind == Kind::Ident && arrow {
            // `app => …`: one parameter without parentheses. An unnamed function's body is never searched for its end.
            if let Some((name, body)) = declared(tokens, at, true).and_then(|name| Some((name, body(tokens, at + 1)?))) {
                functions.push(Function {
                    name,
                    parameters: vec![Some(token.text.clone())],
                    body,
                });
            }
            continue;
        }
        if !token.is("(") {
            continue;
        }
        let Some(close) = closing(tokens, at) else {
            continue;
        };
        let returns = return_type_end(tokens, close + 1);
        let arrow = tokens.get(returns).is_some_and(|token| token.is("=>"));
        if arrow || tokens.get(returns).is_some_and(|token| token.is("{")) {
            if let Some((name, body)) = declared(tokens, at, arrow).and_then(|name| Some((name, body(tokens, returns)?))) {
                functions.push(Function {
                    name,
                    parameters: parameters(&tokens[at + 1..close]),
                    body,
                });
            }
            continue;
        }
        let Some(callee) = at.checked_sub(1).map(|index| &tokens[index]) else {
            continue;
        };
        if callee.kind != Kind::Ident || HEADS.contains(&callee.text.as_str()) {
            continue;
        }
        let names: Vec<Option<String>> = arguments(&tokens[at + 1..close]).iter().map(name).collect();
        if names.iter().any(Option::is_some) {
            invocations.push(Invocation {
                name: callee.text.clone(),
                arguments: names,
                at: at - 1,
            });
        }
    }
    (functions, invocations)
}

/// The index past a return type annotation (`: Promise<void>`) starting at `from`, or `from` when there is none.
fn return_type_end(tokens: &[Token], from: usize) -> usize {
    if !tokens.get(from).is_some_and(|token| token.is(":")) {
        return from;
    }
    let mut at = from + 1;
    while let Some(token) = tokens.get(at) {
        if token.kind == Kind::Ident || token.is(".") || token.is("|") || token.is("&") {
            at += 1;
        } else if token.is("[") {
            at = closing(tokens, at).map_or(tokens.len(), |close| close + 1);
        } else if token.is("<") && skip_angles(tokens, at) > at {
            at = skip_angles(tokens, at);
        } else {
            break;
        }
    }
    at
}

/// The tokens of a function's body that starts at `from` (after its parameters and return type): a block, or an arrow
/// function's expression, which ends at the first `,`, `;` or closing bracket outside its own brackets.
fn body(tokens: &[Token], from: usize) -> Option<Range<usize>> {
    let block = |open: usize| closing(tokens, open).map(|close| open..close + 1);
    let token = tokens.get(from)?;
    if token.is("{") {
        return block(from);
    }
    if !token.is("=>") {
        return None;
    }
    let start = from + 1;
    if tokens.get(start).is_some_and(|token| token.is("{")) {
        return block(start);
    }
    let mut at = start;
    while let Some(token) = tokens.get(at) {
        if let Some(close) = closing(tokens, at) {
            at = close + 1;
            continue;
        }
        if token.kind == Kind::Punct && matches!(token.text.as_str(), "," | ";" | ")" | "]" | "}") {
            break;
        }
        at += 1;
    }
    Some(start..at)
}

/// The name of the function whose parameters start at `start`: `name` in `function name(` and a method's `name(`
/// (for a block body, not an arrow), and in `name = (…) =>`, `name: (…) =>` and `name = function (…)`, `async` allowed
/// before the parameters or `function`.
fn declared(tokens: &[Token], start: usize, arrow: bool) -> Option<String> {
    let mut at = start.checked_sub(1)?;
    let before = &tokens[at];
    if !arrow && before.kind == Kind::Ident && !HEADS.contains(&before.text.as_str()) && !before.is_word("async") {
        return Some(before.text.clone());
    }
    if !arrow && before.is_word("function") {
        at = at.checked_sub(1)?;
    }
    if tokens[at].is_word("async") {
        at = at.checked_sub(1)?;
    }
    let name = &tokens[at.checked_sub(1)?];
    let assigned = tokens[at].is("=") || tokens[at].is(":");
    (assigned && name.kind == Kind::Ident).then(|| name.text.clone())
}

/// Each parameter's name, past its decorators and modifiers; `None` for a destructuring pattern or a rest.
fn parameters(tokens: &[Token]) -> Vec<Option<String>> {
    split(tokens, true).into_iter().map(parameter).collect()
}

fn parameter(part: &[Token]) -> Option<String> {
    let mut at = 0;
    while part.get(at).is_some_and(|token| token.is("@")) {
        at = decorator(part, at)?.1;
    }
    let modifier = |token: &Token| PARAMETER_MODIFIERS.iter().any(|word| token.is_word(word));
    while part.get(at).is_some_and(modifier) && part.get(at + 1).is_some_and(|next| next.kind == Kind::Ident) {
        at += 1;
    }
    let name = part.get(at).filter(|token| token.kind == Kind::Ident)?;
    let follows = part.get(at + 1).is_none_or(|next| next.is(":") || next.is("?") || next.is("="));
    follows.then(|| name.text.clone())
}

/// An argument's name or member, `app` or `this.app`, when it is one.
fn name(argument: &Expr) -> Option<String> {
    let Expr::Other(text) = argument else {
        return None;
    };
    let identifier = |part: &str| !part.is_empty() && part.chars().all(|c| c == '_' || c == '$' || c.is_alphanumeric());
    text.split('.').all(identifier).then(|| text.clone())
}
