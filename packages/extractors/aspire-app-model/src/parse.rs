//! Reads lexed C# into what an AppHost is written in: blocks and statements,
//! method declarations (the helpers it calls), and fluent call chains.
//! Anything else is kept as its text, never rejected.

use crate::lexer::{Kind, Token};

/// A statement, or a block with the tokens before its `{` (`if (x)`, a method's signature, `namespace N`).
#[derive(Debug)]
pub(crate) enum Item {
    Statement(Vec<Token>),
    Block { head: Vec<Token>, body: Vec<Item> },
}

/// The statements and blocks of a file.
pub(crate) fn items(tokens: &[Token]) -> Vec<Item> {
    let mut position = 0;
    let mut items = block(tokens, &mut position);
    // A stray `}` closes nothing: read on.
    while position < tokens.len() {
        position += 1;
        items.extend(block(tokens, &mut position));
    }
    items
}

fn block(tokens: &[Token], position: &mut usize) -> Vec<Item> {
    let mut items = Vec::new();
    let mut current: Vec<Token> = Vec::new();
    let mut depth = 0usize;
    while *position < tokens.len() {
        let token = &tokens[*position];
        if token.is("(") || token.is("[") {
            depth += 1;
        } else if token.is(")") || token.is("]") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.is(";") {
            *position += 1;
            if !current.is_empty() {
                items.push(Item::Statement(std::mem::take(&mut current)));
            }
            continue;
        } else if depth == 0 && token.is("}") {
            *position += 1;
            if !current.is_empty() {
                items.push(Item::Statement(current));
            }
            return items;
        } else if depth == 0 && token.is("{") {
            if expression_brace(&current) {
                // An initializer, a lambda's body or a switch expression: part of the statement.
                let mut braces = 0usize;
                while *position < tokens.len() {
                    let token = &tokens[*position];
                    if token.is("{") {
                        braces += 1;
                    } else if token.is("}") {
                        braces -= 1;
                    }
                    current.push(token.clone());
                    *position += 1;
                    if braces == 0 {
                        break;
                    }
                }
                continue;
            }
            *position += 1;
            let body = block(tokens, position);
            items.push(Item::Block {
                head: std::mem::take(&mut current),
                body,
            });
            continue;
        }
        current.push(token.clone());
        *position += 1;
    }
    if !current.is_empty() {
        items.push(Item::Statement(current));
    }
    items
}

/// Whether a `{` after `head` belongs to an expression rather than opening a block.
fn expression_brace(head: &[Token]) -> bool {
    let Some(first) = head.first() else {
        return false;
    };
    if ["return", "yield", "throw", "await"].iter().any(|word| first.keyword(word)) {
        return true;
    }
    let mut depth = 0usize;
    for token in head {
        if token.is("(") || token.is("[") {
            depth += 1;
        } else if token.is(")") || token.is("]") {
            depth = depth.saturating_sub(1);
        } else if depth == 0
            && (["=", "=>", "??=", "+=", "-=", "??"].iter().any(|op| token.is(op))
                || token.keyword("new")
                || (token.keyword("switch") && !first.keyword("switch")))
        {
            return true;
        }
    }
    false
}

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
    Lambda,
    Other(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Arg {
    pub name: Option<String>,
    pub value: Expr,
    pub text: String,
}

/// Splits `tokens` at each `separator` outside brackets.
pub(crate) fn split<'a>(tokens: &'a [Token], separator: &str) -> Vec<&'a [Token]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (index, token) in tokens.iter().enumerate() {
        if token.is("(") || token.is("[") || token.is("{") {
            depth += 1;
        } else if token.is(")") || token.is("]") || token.is("}") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.is(separator) {
            parts.push(&tokens[start..index]);
            start = index + 1;
        }
    }
    parts.push(&tokens[start..]);
    parts
}

/// The index of the first `punct` outside brackets.
pub(crate) fn find(tokens: &[Token], punct: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        if token.is("(") || token.is("[") || token.is("{") {
            depth += 1;
        } else if token.is(")") || token.is("]") || token.is("}") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.is(punct) {
            return Some(index);
        }
    }
    None
}

/// The index of the bracket closing the one at `open`.
pub(crate) fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.is("(") || token.is("[") || token.is("{") {
            depth += 1;
        } else if token.is(")") || token.is("]") || token.is("}") {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// The index after a generic argument list that opens at `open` (`<`), when one does.
fn generics_end(tokens: &[Token], open: usize) -> Option<usize> {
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
    let first = tokens.first()?;
    let (mut expr, mut index) = match &first.kind {
        Kind::Str(value) => (Expr::Str(value.clone()), 1),
        Kind::Ident => member(None, tokens, 0)?,
        Kind::Punct if first.is("(") => {
            let close = closing(tokens, 0)?;
            (expression(&tokens[1..close]), close + 1)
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

fn argument(tokens: &[Token]) -> Arg {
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

/// A method declaration: its name, parameters and body (a block's items, or an expression body).
#[derive(Debug)]
pub(crate) struct Method<'a> {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub returns_void: bool,
    pub body: Body<'a>,
}

#[derive(Debug)]
pub(crate) enum Body<'a> {
    Block(&'a [Item]),
    Expression(Expr),
}

#[derive(Debug)]
pub(crate) struct Parameter {
    pub name: String,
    /// `this`: the receiver of an extension method.
    pub receiver: bool,
    pub default: Option<Expr>,
}

const NOT_METHODS: [&str; 22] = [
    "if",
    "else",
    "while",
    "for",
    "foreach",
    "switch",
    "using",
    "lock",
    "catch",
    "return",
    "new",
    "await",
    "var",
    "fixed",
    "checked",
    "unchecked",
    "when",
    "throw",
    "nameof",
    "typeof",
    "sizeof",
    "default",
];

/// The method a block's head or an expression-bodied statement declares, if it declares one.
pub(crate) fn method<'a>(head: &[Token], body: Option<&'a [Item]>) -> Option<Method<'a>> {
    let first = head.first()?;
    if NOT_METHODS.iter().any(|word| first.keyword(word)) || first.is("(") {
        return None;
    }
    let open = head.iter().position(|t| t.is("("))?;
    // The name, possibly followed by a generic parameter list.
    let mut name_at = open.checked_sub(1)?;
    if head[name_at].is(">") {
        let mut depth = 0usize;
        loop {
            if head[name_at].is(">") {
                depth += 1;
            } else if head[name_at].is("<") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            name_at = name_at.checked_sub(1)?;
        }
        name_at = name_at.checked_sub(1)?;
    }
    let name = head[name_at].ident()?;
    if NOT_METHODS.contains(&name) || name_at == 0 {
        return None;
    }
    // A declaration's name follows its return type (or a modifier), never a `.` or an operator.
    let before = &head[..name_at];
    let last = before.last()?;
    if !(last.kind == Kind::Ident || last.is(">") || last.is("]") || last.is("?"))
        || before.iter().any(|t| t.is("=") || t.is("=>") || t.is("("))
    {
        return None;
    }
    let close = closing(head, open)?;
    let parameters = if close == open + 1 {
        Vec::new()
    } else {
        split(&head[open + 1..close], ",").into_iter().filter_map(parameter).collect()
    };
    let returns_void = before.iter().any(|t| t.keyword("void")) || before.last().is_some_and(|t| t.keyword("Task"));
    let rest = &head[close + 1..];
    let body = match body {
        Some(items) => Body::Block(items),
        None => {
            let arrow = rest.iter().position(|t| t.is("=>"))?;
            Body::Expression(expression(&rest[arrow + 1..]))
        }
    };
    Some(Method {
        name: name.to_owned(),
        parameters,
        returns_void,
        body,
    })
}

fn parameter(tokens: &[Token]) -> Option<Parameter> {
    let (declaration, default) = match find(tokens, "=") {
        Some(equals) => (&tokens[..equals], Some(expression(&tokens[equals + 1..]))),
        None => (tokens, None),
    };
    let name = declaration.last()?.ident()?.to_owned();
    Some(Parameter {
        name,
        receiver: declaration.first().is_some_and(|t| t.keyword("this")),
        default,
    })
}
