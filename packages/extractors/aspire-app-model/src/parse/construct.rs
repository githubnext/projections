//! What an AppHost constructs: objects (`new T(args) { A = a }`), arrays and collection expressions, read for what
//! they hold.

use super::expr::{Expr, argument, expression, generics_end};
use super::{closing, find, split};
use crate::lexer::{Kind, Token};

/// `new T(args) { … }`, `new T[] { … }`, `new[] { … }` or a target-typed `new(args)`, and the index after it.
pub(super) fn construction(tokens: &[Token]) -> Option<(Expr, usize)> {
    let mut index = 1;
    let mut type_name = None;
    while let Some(token) = tokens.get(index) {
        if token.kind == Kind::Ident || token.is(".") || token.is("::") || token.is("?") {
            if let Some(name) = token.ident() {
                type_name = Some(name.to_owned());
            }
            index += 1;
        } else if token.is("<") {
            index = generics_end(tokens, index)?;
        } else if token.is("[") {
            // An array's rank or size: `new T[]`, `new[]`.
            index = closing(tokens, index)? + 1;
        } else {
            break;
        }
    }
    let mut args = Vec::new();
    if tokens.get(index).is_some_and(|t| t.is("(")) {
        let close = closing(tokens, index)?;
        let inner = &tokens[index + 1..close];
        if !inner.is_empty() {
            args = super::lambda::list(inner).into_iter().map(argument).collect();
        }
        index = close + 1;
    }
    let mut members = Vec::new();
    if tokens.get(index).is_some_and(|t| t.is("{")) {
        let close = closing(tokens, index)?;
        members = elements(&tokens[index + 1..close]);
        index = close + 1;
    }
    Some((Expr::New { type_name, args, members }, index))
}

/// The elements of an object or collection initializer: `Name = value` sets a member, `[key] = value` an indexer's
/// entry, `{ key, value }` a dictionary's; anything else is an element.
pub(super) fn elements(tokens: &[Token]) -> Vec<(Option<String>, Expr)> {
    let mut found = Vec::new();
    for element in split(tokens, ",").into_iter().filter(|element| !element.is_empty()) {
        if element.len() > 2 && element[0].kind == Kind::Ident && element[1].is("=") {
            found.push((Some(element[0].text.clone()), expression(&element[2..])));
        } else if element[0].is("[")
            && let Some(equals) = find(element, "=")
        {
            found.push((None, expression(&element[equals + 1..])));
        } else if element[0].is("{")
            && let Some(close) = closing(element, 0)
        {
            found.extend(split(&element[1..close], ",").into_iter().map(|part| (None, expression(part))));
        } else {
            found.push((None, expression(element)));
        }
    }
    found
}
