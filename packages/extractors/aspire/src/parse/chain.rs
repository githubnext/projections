//! Primary expressions and what follows them: member accesses, calls, indexers, tuples and parenthesized expressions
//! (`builder.AddRedis("cache").WithDataVolume()`).

use super::construct::{construction, elements};
use super::expr::{Expr, argument, expression, generics_end, text};
use super::{closing, member_access, split};
use crate::lexer::{Kind, Token};

/// A primary expression and its member accesses and calls: `builder.AddRedis("cache").WithDataVolume()`.
pub(super) fn chain(tokens: &[Token]) -> Option<Expr> {
    // `global::Aspire.Hosting.DistributedApplication` names what `Aspire.Hosting.DistributedApplication` does.
    // The first name keeps its `global::`, so a constant it names is only the one in that namespace.
    if tokens.first().is_some_and(|t| t.keyword("global")) && tokens.get(1).is_some_and(|t| t.is("::")) {
        return chain(&tokens[2..]).map(global);
    }
    let first = tokens.first()?;
    let (mut expr, mut index) = match &first.kind {
        Kind::Str(value) => (Expr::Str(value.clone()), 1),
        Kind::Ident if first.keyword("new") => construction(tokens)?,
        Kind::Ident => member(None, tokens, 0)?,
        Kind::Punct if first.is("(") => {
            let close = closing(tokens, 0)?;
            let inner = &tokens[1..close];
            let parts = super::lambda::list(inner);
            if parts.len() > 1 {
                // A tuple: `("api", true)`, `(Name: "api", Mail: true)`.
                let members = parts
                    .into_iter()
                    .map(|part| match part {
                        [name, colon, rest @ ..] if name.kind == Kind::Ident && colon.is(":") && !rest.is_empty() => {
                            (Some(name.text.clone()), expression(rest))
                        }
                        _ => (None, expression(part)),
                    })
                    .collect();
                let tuple = Expr::New {
                    type_name: None,
                    args: Vec::new(),
                    members,
                };
                (tuple, close + 1)
            } else {
                (expression(inner), close + 1)
            }
        }
        Kind::Punct if first.is("[") => {
            let close = closing(tokens, 0)?;
            let members = elements(&tokens[1..close]);
            (
                Expr::New {
                    type_name: None,
                    args: Vec::new(),
                    members,
                },
                close + 1,
            )
        }
        _ => return None,
    };
    while index < tokens.len() {
        let token = &tokens[index];
        if token.is("!") {
            index += 1;
        } else if let Some(name) = member_access(tokens, index) {
            let (next_expr, next) = member(Some(expr), tokens, name)?;
            expr = next_expr;
            index = next;
        } else if token.is("[") || (token.is("?") && tokens.get(index + 1).is_some_and(|t| t.is("["))) {
            let open = if token.is("?") { index + 1 } else { index };
            let close = closing(tokens, open)?;
            expr = Expr::Index {
                target: Box::new(expr),
                key: Box::new(expression(&tokens[open + 1..close])),
            };
            index = close + 1;
        } else {
            return None;
        }
    }
    Some(expr)
}

/// `expr` with its first name qualified from the global namespace (`global::Shop`).
fn global(expr: Expr) -> Expr {
    match expr {
        Expr::Name(name) => Expr::Name(format!("global::{name}")),
        Expr::Member { target, name } => Expr::Member {
            target: Box::new(global(*target)),
            name,
        },
        Expr::Call {
            target: Some(target),
            name,
            generics,
            args,
            line,
        } => Expr::Call {
            target: Some(Box::new(global(*target))),
            name,
            generics,
            args,
            line,
        },
        other => other,
    }
}

/// The member access or call whose name is at `at`, on `target`, and the index after it.
fn member(target: Option<Expr>, tokens: &[Token], at: usize) -> Option<(Expr, usize)> {
    let name = tokens.get(at)?.ident()?.to_owned();
    let line = tokens[at].line;
    let mut index = at + 1;
    let mut generics = Vec::new();
    if let Some(end) = generics_end(tokens, index)
        && tokens.get(end).is_some_and(|t| t.is("("))
    {
        generics = split(&tokens[index + 1..end - 1], ",").into_iter().map(text).collect();
        index = end;
    }
    if tokens.get(index).is_some_and(|t| t.is("(")) {
        let close = closing(tokens, index)?;
        let inner = &tokens[index + 1..close];
        let args = if inner.is_empty() {
            Vec::new()
        } else {
            super::lambda::list(inner).into_iter().map(argument).collect()
        };
        if target.is_none() && name == "nameof" {
            let named = inner.last().map(|t| t.text.clone());
            return Some((Expr::Str(named), close + 1));
        }
        return Some((
            Expr::Call {
                target: target.map(Box::new),
                name,
                generics,
                args,
                line,
            },
            close + 1,
        ));
    }
    let expr = match target {
        Some(target) => Expr::Member {
            target: Box::new(target),
            name,
        },
        None => Expr::Name(name),
    };
    Some((expr, index))
}
