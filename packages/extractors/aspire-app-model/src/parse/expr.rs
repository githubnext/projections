//! Expressions as an AppHost writes them: fluent call chains, constant strings and what combines them.

use super::construct::{construction, elements};
use super::{closing, find, split};
use crate::lexer::{Kind, Token};

/// Tokens as one line of code: a space only where two words would otherwise join.
pub(crate) fn text(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut previous: Option<&Token> = None;
    for token in tokens {
        if let Some(previous) = previous {
            let word = |t: &Token| !matches!(t.kind, Kind::Punct);
            if (word(previous) && word(token))
                || previous.is(",")
                || token.is("=>")
                || previous.is("=>")
                || token.is("=")
                || previous.is("=")
                || previous.is(":") && token.kind != Kind::Punct
            {
                out.push(' ');
            }
        }
        out.push_str(&token.text);
        previous = Some(token);
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Str(Option<String>),
    Name(String),
    Call {
        target: Option<Box<Expr>>,
        name: String,
        generics: Vec<String>,
        args: Vec<Arg>,
        line: usize,
    },
    Member {
        target: Box<Expr>,
        name: String,
    },
    /// `a + b`: a constant when every part is.
    Concat(Vec<Expr>),
    /// `c ? a : b`, `a ?? b`: either value.
    Either(Vec<Expr>),
    /// `new T(args) { A = a, … }`, `new[] { a, b }` or a collection expression `[a, b]`: what an object or
    /// collection is made of, each with the member it sets when it names one. `type_name` is the type's own name.
    New {
        type_name: Option<String>,
        args: Vec<Arg>,
        members: Vec<(Option<String>, Expr)>,
    },
    Lambda,
    Other(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Arg {
    pub name: Option<String>,
    pub value: Expr,
    pub text: String,
}

/// The index after a generic argument list that opens at `open` (`<`), when one does.
pub(super) fn generics_end(tokens: &[Token], open: usize) -> Option<usize> {
    if !tokens.get(open)?.is("<") {
        return None;
    }
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        match token.text.as_str() {
            "<" => depth += 1,
            ">" => {
                depth -= 1;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            "." | "," | "?" | "[" | "]" | "::" => {}
            _ if token.kind == Kind::Ident => {}
            _ => return None,
        }
    }
    None
}

pub(crate) fn expression(tokens: &[Token]) -> Expr {
    let mut tokens = tokens;
    while let Some(first) = tokens.first() {
        if first.keyword("await") || first.keyword("ref") || first.keyword("out") || first.keyword("in") {
            tokens = &tokens[1..];
        } else {
            break;
        }
    }
    if tokens.is_empty() {
        return Expr::Other(String::new());
    }
    if find(tokens, "=>").is_some() {
        return Expr::Lambda;
    }
    if let Some(question) = find(tokens, "?") {
        let rest = &tokens[question + 1..];
        if let Some(colon) = find(rest, ":") {
            return Expr::Either(vec![expression(&rest[..colon]), expression(&rest[colon + 1..])]);
        }
    }
    let coalesced = split(tokens, "??");
    if coalesced.len() > 1 {
        return Expr::Either(coalesced.into_iter().map(expression).collect());
    }
    let parts = split(tokens, "+");
    if parts.len() > 1 && parts.iter().all(|part| !part.is_empty()) {
        return Expr::Concat(parts.into_iter().map(expression).collect());
    }
    chain(tokens).unwrap_or_else(|| Expr::Other(text(tokens)))
}

/// A primary expression and its member accesses and calls: `builder.AddRedis("cache").WithDataVolume()`.
fn chain(tokens: &[Token]) -> Option<Expr> {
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
            (expression(&tokens[1..close]), close + 1)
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
        } else if token.is(".") || token.is("?.") {
            let (next_expr, next) = member(Some(expr), tokens, index + 1)?;
            expr = next_expr;
            index = next;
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
            split(inner, ",").into_iter().map(argument).collect()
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

pub(super) fn argument(tokens: &[Token]) -> Arg {
    let named = tokens.len() > 2 && tokens[0].kind == Kind::Ident && tokens[1].is(":");
    let (name, value) = if named {
        (Some(tokens[0].text.clone()), &tokens[2..])
    } else {
        (None, tokens)
    };
    Arg {
        name,
        value: expression(value),
        text: text(tokens),
    }
}
