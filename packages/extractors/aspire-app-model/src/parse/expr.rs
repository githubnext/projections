//! Expressions as an AppHost writes them: fluent call chains, constant strings and what combines them.

use super::{find, split};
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
    /// `c ? a : b`: its test, read for what it calls, and its value.
    Tested {
        test: Box<Expr>,
        value: Box<Expr>,
    },
    /// `new T(args) { A = a, … }`, `new[] { a, b }` or a collection expression `[a, b]`: what an object or
    /// collection is made of, each with the member it sets when it names one. `type_name` is the type's own name.
    New {
        type_name: Option<String>,
        args: Vec<Arg>,
        members: Vec<(Option<String>, Expr)>,
    },
    /// `x => body`, `(x, y) => { … }`: its parameters' names and its body.
    Lambda {
        parameters: Vec<String>,
        body: LambdaBody,
    },
    /// `subject switch { pattern => value, … }`: each arm's pattern (`None` for `_`) and value.
    Switch {
        subject: Box<Expr>,
        arms: Vec<Arm>,
    },
    /// `target[key]`.
    Index {
        target: Box<Expr>,
        key: Box<Expr>,
    },
    Other(String),
}

#[derive(Clone, Debug)]
pub(crate) enum LambdaBody {
    Expression(Box<Expr>),
    Block(Vec<super::Item>),
}

#[derive(Clone, Debug)]
pub(crate) struct Arm {
    /// The constant it matches (`Service.Api`, `"api"`); `None` for a discard (`_`), which matches anything.
    pub pattern: Option<Expr>,
    /// Whether more than a constant decides it (a `when` guard, a type, `not`, `or`): whether it matches is unknown.
    pub undecided: bool,
    pub value: Expr,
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
    if let Some(arrow) = find(tokens, "=>") {
        return super::lambda::lambda(&tokens[..arrow], &tokens[arrow + 1..]);
    }
    if let Some(switch) = super::lambda::switch_expression(tokens) {
        return switch;
    }
    if let Some(question) = find(tokens, "?") {
        let rest = &tokens[question + 1..];
        if let Some(colon) = find(rest, ":") {
            return Expr::Tested {
                test: Box::new(expression(&tokens[..question])),
                value: Box::new(Expr::Either(vec![expression(&rest[..colon]), expression(&rest[colon + 1..])])),
            };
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
    super::chain::chain(tokens).unwrap_or_else(|| Expr::Other(text(tokens)))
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
