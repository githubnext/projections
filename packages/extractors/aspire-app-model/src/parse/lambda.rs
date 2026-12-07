//! Lambdas (`x => …`) and `switch` expressions: the expressions whose parts are written with `=>`.

use super::expr::generics_end;
use super::expr::{Arm, Expr, LambdaBody, expression};
use super::{closing, find, parameters};
use crate::lexer::Token;

/// A lambda: its parameters (`x`, `(x, y)`, `(Type x)`, `static x`, `async x`) and its body.
pub(super) fn lambda(head: &[Token], body: &[Token]) -> Expr {
    let head: Vec<&Token> = head.iter().filter(|t| !t.keyword("static") && !t.keyword("async")).collect();
    let parameters = match head.as_slice() {
        [name] => name.ident().map(str::to_owned).into_iter().collect(),
        _ => {
            let open = head.iter().position(|t| t.is("("));
            let tokens: Vec<Token> = open.map_or_else(Vec::new, |open| head[open..].iter().map(|t| (*t).clone()).collect());
            match closing(&tokens, 0) {
                Some(close) if close > 1 => parameters(&tokens[1..close])
                    .into_iter()
                    .filter_map(|parameter| parameter.last()?.ident().map(str::to_owned))
                    .collect(),
                _ => Vec::new(),
            }
        }
    };
    let body = match body {
        [open, inner @ .., _] if open.is("{") && closing(body, 0) == Some(body.len() - 1) => LambdaBody::Block(super::items(inner)),
        _ => LambdaBody::Expression(Box::new(expression(body))),
    };
    Expr::Lambda { parameters, body }
}

/// `subject switch { pattern => value, … }`, when `tokens` are one.
pub(super) fn switch_expression(tokens: &[Token]) -> Option<Expr> {
    let mut depth = 0usize;
    let at = tokens.iter().enumerate().find_map(|(index, token)| {
        if token.is("(") || token.is("[") || token.is("{") {
            depth += 1;
        } else if token.is(")") || token.is("]") || token.is("}") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.keyword("switch") {
            return Some(index);
        }
        None
    })?;
    let open = at + 1;
    if at == 0 || !tokens.get(open)?.is("{") || closing(tokens, open)? != tokens.len() - 1 {
        return None;
    }
    let arms = list(&tokens[open + 1..tokens.len() - 1])
        .into_iter()
        .filter(|arm| !arm.is_empty())
        .filter_map(|arm| {
            let arrow = find(arm, "=>")?;
            let pattern = &arm[..arrow];
            let discard = matches!(pattern, [only] if only.keyword("_"));
            let undecided = !discard && pattern.iter().any(|t| t.keyword("when") || is_pattern_word(t));
            Some(Arm {
                pattern: (!discard).then(|| expression(pattern)),
                undecided,
                value: expression(&arm[arrow + 1..]),
            })
        })
        .collect();
    Some(Expr::Switch {
        subject: Box::new(expression(&tokens[..at])),
        arms,
    })
}

/// A list of expressions (a switch expression's arms, a call's arguments, a tuple's elements): `tokens` split at each
/// `,` outside brackets and a generic call's type arguments (`AddService<Projects.Api, Settings>(…)`).
pub(super) fn list(tokens: &[Token]) -> Vec<&[Token]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.is("(") || token.is("[") || token.is("{") {
            depth += 1;
        } else if token.is(")") || token.is("]") || token.is("}") {
            depth = depth.saturating_sub(1);
        } else if token.is("<")
            && let Some(end) = generics_end(tokens, index)
            && tokens.get(end).is_some_and(|next| next.is("("))
        {
            index = end;
            continue;
        } else if depth == 0 && token.is(",") {
            parts.push(&tokens[start..index]);
            start = index + 1;
        }
        index += 1;
    }
    parts.push(&tokens[start..]);
    parts
}

/// A word that makes a switch arm's pattern more than a constant: `not`, `or`, `and`, `var`, `is`, `null`, `_`.
fn is_pattern_word(token: &Token) -> bool {
    ["not", "or", "and", "var", "is", "null", "_"]
        .iter()
        .any(|word| token.keyword(word))
}
